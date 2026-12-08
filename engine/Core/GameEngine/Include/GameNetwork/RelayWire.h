// Wire format and settings for tunnelling engine UDP through the launcher's relay agent.
// Mirrors shared/src/lib.rs in the launcher repo (golden bytes are checked on both sides).
// Enabled by env: GEN_RELAY=127.0.0.1:<agent port>, GEN_RELAY_VIP=<our virtual ip>. Pure C++, no sockets.
#pragma once

#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>

namespace RelayWire
{

enum Tag : uint8_t { TagBcast = 4, TagData = 5, TagBind = 7, TagCrc = 15, TagDesync = 16, TagAuth = 17 };
static const size_t HEADER = 9; // tag + vip(4) + src port(2) + dst port(2)

struct Config
{
	bool on;
	uint32_t agentIp; // host order
	uint16_t agentPort;
	uint32_t vip;     // host order
	bool hasToken;
	uint8_t token[16]; // GEN_RELAY_TOKEN: proves to the agent that we are the engine the launcher started
};

inline bool parseIp(const char *s, uint32_t &ip)
{
	unsigned a, b, c, d;
	if (!s || sscanf(s, "%u.%u.%u.%u", &a, &b, &c, &d) != 4 || a > 255 || b > 255 || c > 255 || d > 255)
		return false;
	ip = (a << 24) | (b << 16) | (c << 8) | d;
	return true;
}

inline bool parseToken(const char *s, uint8_t *out)
{
	if (!s || strlen(s) != 32)
		return false;
	for (int i = 0; i < 16; i++)
	{
		unsigned v;
		char pair[3] = { s[i * 2], s[i * 2 + 1], 0 };
		char *end = nullptr;
		v = (unsigned)strtoul(pair, &end, 16);
		if (!end || *end != 0)
			return false;
		out[i] = (uint8_t)v;
	}
	return true;
}

inline Config parseConfig(const char *relay, const char *vip, const char *token = nullptr)
{
	Config c = {};
	unsigned port = 0;
	char host[64];
	if (!relay || !vip || sscanf(relay, "%63[0-9.]:%u", host, &port) != 2 || port == 0 || port > 65535)
		return c;
	if (parseIp(host, c.agentIp) && parseIp(vip, c.vip))
	{
		c.agentPort = (uint16_t)port;
		c.on = true;
		c.hasToken = parseToken(token, c.token);
	}
	return c;
}

inline const Config &config()
{
	static const Config c = parseConfig(getenv("GEN_RELAY"), getenv("GEN_RELAY_VIP"), getenv("GEN_RELAY_TOKEN"));
	return c;
}

inline void put32(uint8_t *o, uint32_t v) { o[0] = v >> 24; o[1] = v >> 16; o[2] = v >> 8; o[3] = v; }
inline void put16(uint8_t *o, uint16_t v) { o[0] = v >> 8; o[1] = v; }

// Engine -> agent. A destination of 255.255.255.255 is the LAN broadcast. Returns bytes written, 0 if cap too small.
inline size_t encode(uint8_t *out, size_t cap, uint32_t dstIp, uint16_t srcPort, uint16_t dstPort, const uint8_t *payload, size_t n)
{
	if (cap < HEADER + n)
		return 0;
	const bool bcast = dstIp == 0xFFFFFFFFu;
	out[0] = bcast ? TagBcast : TagData;
	put32(out + 1, bcast ? 0 : dstIp);
	put16(out + 5, srcPort);
	put16(out + 7, dstPort);
	memcpy(out + HEADER, payload, n);
	return HEADER + n;
}

// Engine -> agent, first from every socket the engine uses: the agent ignores a local address until it has seen this.
inline size_t encodeAuth(uint8_t *out, const uint8_t *token)
{
	out[0] = TagAuth;
	memcpy(out + 1, token, 16);
	return 17;
}

inline size_t encodeBind(uint8_t *out, uint16_t port)
{
	out[0] = TagBind;
	put16(out + 1, port);
	return 3;
}

// Agent -> engine. Anything that is not a Bcast/Data packet is ignored (returns false).
inline bool decode(const uint8_t *in, size_t n, uint32_t &srcIp, uint16_t &srcPort, uint16_t &dstPort, const uint8_t *&payload, size_t &payloadLen)
{
	if (n < HEADER || (in[0] != TagBcast && in[0] != TagData))
		return false;
	srcIp = ((uint32_t)in[1] << 24) | ((uint32_t)in[2] << 16) | ((uint32_t)in[3] << 8) | in[4];
	srcPort = (uint16_t)((in[5] << 8) | in[6]);
	dstPort = (uint16_t)((in[7] << 8) | in[8]);
	payload = in + HEADER;
	payloadLen = n - HEADER;
	return true;
}

// Engine -> agent: this machine's simulation checksum for a game frame; `host` is true on the game host, whose simulation
// is the master the others are measured against. The relay compares every player's checksum.
inline size_t encodeCrc(uint8_t *out, uint32_t frame, uint32_t crc, bool host)
{
	out[0] = TagCrc;
	put32(out + 1, frame);
	put32(out + 5, crc);
	out[9] = host ? 1 : 0;
	return 10;
}

inline uint32_t get32(const uint8_t *in) { return ((uint32_t)in[0] << 24) | ((uint32_t)in[1] << 16) | ((uint32_t)in[2] << 8) | in[3]; }

// Agent -> engine: the relay found that the players' checksums for `frame` differ. If `certain`, the entries marked `odd`
// are the players that diverged from the master (the host if `host` is set, otherwise the majority); otherwise nobody can
// say who is right.
static const int MaxSyncPlayers = 8;
struct Desync
{
	uint32_t frame;
	bool certain;
	uint32_t host; // host order; 0 when the verdict did not go by the host
	int count;
	uint32_t vip[MaxSyncPlayers]; // host order, same as the game's slot addresses
	uint32_t crc[MaxSyncPlayers];
	bool odd[MaxSyncPlayers];
};

inline bool decodeDesync(const uint8_t *in, size_t n, Desync &d)
{
	// tag, frame (4), certain (1), host (4), count (1), then count * (virtual address 4, checksum 4, odd 1)
	if (n < 11 || in[0] != TagDesync)
		return false;
	const int count = in[10];
	if (count > MaxSyncPlayers || n != (size_t)(11 + count * 9))
		return false;
	d.frame = get32(in + 1);
	d.certain = in[5] != 0;
	d.host = get32(in + 6);
	d.count = count;
	for (int i = 0; i < count; ++i)
	{
		const uint8_t *e = in + 11 + i * 9;
		d.vip[i] = get32(e);
		d.crc[i] = get32(e + 4);
		d.odd[i] = e[8] != 0;
	}
	return true;
}

}

// Implemented in udp.cpp (the engine target): send our checksum to the agent; take the relay's latest verdict, if any.
void RelayWire_ReportCrc(uint32_t frame, uint32_t crc, bool host);
// Remember which frame a checksum was taken at. The checksum message is only executed a few frames later (and at
// different frames on different machines), so the report below is filed under the frame it was taken at.
void RelayWire_NoteCrc(uint32_t frame, uint32_t crc);
bool RelayWire_TakeDesync(RelayWire::Desync &out);
