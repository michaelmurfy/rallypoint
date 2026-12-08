/*
**	Command & Conquer Generals Zero Hour(tm)
**	Copyright 2025 Electronic Arts Inc.
**
**	This program is free software: you can redistribute it and/or modify
**	it under the terms of the GNU General Public License as published by
**	the Free Software Foundation, either version 3 of the License, or
**	(at your option) any later version.
**
**	This program is distributed in the hope that it will be useful,
**	but WITHOUT ANY WARRANTY; without even the implied warranty of
**	MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
**	GNU General Public License for more details.
**
**	You should have received a copy of the GNU General Public License
**	along with this program.  If not, see <http://www.gnu.org/licenses/>.
*/

////////////////////////////////////////////////////////////////////////////////
//																																						//
//  (c) 2001-2003 Electronic Arts Inc.																				//
//																																						//
////////////////////////////////////////////////////////////////////////////////

// FILE: QuotedPrintable.cpp /////////////////////////////////////////////////////////
// Author: Matt Campbell, February 2002
// Description: Quoted-printable encode/decode
////////////////////////////////////////////////////////////////////////////
#include "PreRTS.h"	// This must go first in EVERY cpp file in the GameEngine

#include "Common/QuotedPrintable.h"

#define MAGIC_CHAR '_'

// takes an integer and returns an ASCII representation
static char intToHexDigit(int num)
{
	if (num<0 || num >15) return '\0';
	if (num<10)
	{
		return '0' + num;
	}
	return 'A' + (num-10);
}

// convert an ASCII representation of a hex digit into the digit itself
static int hexDigitToInt(char c)
{
	if (c <= '9' && c >= '0') return (c - '0');
	if (c <= 'f' && c >= 'a') return (c - 'a' + 10);
	if (c <= 'F' && c >= 'A') return (c - 'A' + 10);
	return 0;
}

// Convert unicode strings into ascii quoted-printable strings
//
// Rallypoint: the stored form is the string as 16-bit little-endian units, two bytes per unit, whatever size wchar_t has.
// The original walked the string's memory two bytes at a time and stopped at two zero bytes, which is only the end of
// the string when wchar_t is 16 bits wide. Where it is 32 bits (macOS) it stopped after the first character, so a
// player name was saved as its first letter and read back as "M".
AsciiString UnicodeStringToQuotedPrintable(UnicodeString original)
{
	static char dest[1024];
	int i = 0;
	const WideChar *w = original.str();
	for (; *w && i < 1017; ++w)
	{
		unsigned long c = static_cast<unsigned long>(*w);
		unsigned units[2] = { static_cast<unsigned>(c & 0xFFFF), 0 };
		int count = 1;
		if (c > 0xFFFF)
		{
			c -= 0x10000;
			units[0] = 0xD800 + static_cast<unsigned>((c >> 10) & 0x3FF);
			units[1] = 0xDC00 + static_cast<unsigned>(c & 0x3FF);
			count = 2;
		}
		for (int u = 0; u < count; ++u)
		{
			const unsigned char bytes[2] = { static_cast<unsigned char>(units[u] & 0xFF), static_cast<unsigned char>((units[u] >> 8) & 0xFF) };
			for (int k = 0; k < 2; ++k)
			{
				if (!isalnum(bytes[k]))
				{
					dest[i++] = MAGIC_CHAR;
					dest[i++] = intToHexDigit(bytes[k] >> 4);
					dest[i++] = intToHexDigit(bytes[k] & 0xf);
				}
				else
				{
					dest[i++] = bytes[k];
				}
			}
		}
	}
	dest[i] = '\0';

	return dest;
}

// Convert ascii strings into ascii quoted-printable strings
AsciiString AsciiStringToQuotedPrintable(AsciiString original)
{
	static char dest[1024];
	const unsigned char *src = reinterpret_cast<const unsigned char *>(original.str());
	int i=0;
	while ( src[0]!='\0' && i<1021 )
	{
		if (!isalnum(*src))
		{
			dest[i++] = MAGIC_CHAR;
			dest[i++] = intToHexDigit((*src)>>4);
			dest[i++] = intToHexDigit((*src)&0xf);
		}
		else
		{
			dest[i++] = *src;
		}
		src ++;
	}
	dest[i] = '\0';

	return dest;
}

// Convert ascii quoted-printable strings into unicode strings (see UnicodeStringToQuotedPrintable for the stored form)
UnicodeString QuotedPrintableToUnicodeString(AsciiString original)
{
	static WideChar dest[1024];
	unsigned char bytes[2048];
	int n = 0;

	const unsigned char *src = reinterpret_cast<const unsigned char *>(original.str());
	while (*src && n < 2046)
	{
		unsigned char value;
		if (*src == MAGIC_CHAR)
		{
			if (src[1] == '\0')
			{
				// string ends with MAGIC_CHAR
				break;
			}
			value = static_cast<unsigned char>(hexDigitToInt(src[1]));
			src++;
			if (src[1] != '\0')
			{
				value = static_cast<unsigned char>(value << 4);
				value = static_cast<unsigned char>(value | hexDigitToInt(src[1]));
				src++;
			}
		}
		else
		{
			value = *src;
		}
		src++;
		bytes[n++] = value;
	}

	// Pairs of bytes are 16-bit units; a surrogate pair is one character where wchar_t is wider than 16 bits.
	int i = 0;
	for (int k = 0; k + 1 < n && i < 1022; k += 2)
	{
		unsigned unit = bytes[k] | (static_cast<unsigned>(bytes[k + 1]) << 8);
		if (sizeof(WideChar) > 2 && unit >= 0xD800 && unit < 0xDC00 && k + 3 < n)
		{
			unsigned low = bytes[k + 2] | (static_cast<unsigned>(bytes[k + 3]) << 8);
			if (low >= 0xDC00 && low < 0xE000)
			{
				dest[i++] = static_cast<WideChar>(0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00));
				k += 2;
				continue;
			}
		}
		dest[i++] = static_cast<WideChar>(unit);
	}
	dest[i] = 0;

	return dest;
}

// Convert ascii quoted-printable strings into ascii strings
AsciiString QuotedPrintableToAsciiString(AsciiString original)
{
	static char dest[1024];
	int i=0;

	unsigned char *c = reinterpret_cast<unsigned char *>(dest);
	const unsigned char *src = reinterpret_cast<const unsigned char *>(original.str());

	while (*src && i<1023)
	{
		if (*src == MAGIC_CHAR)
		{
			if (src[1] == '\0')
			{
				// string ends with MAGIC_CHAR
				break;
			}
			*c = hexDigitToInt(src[1]);
			src++;
			if (src[1] != '\0')
			{
				*c = *c<<4;
				*c = *c | hexDigitToInt(src[1]);
				src++;
			}
		}
		else
		{
			*c = *src;
		}
		src++;
		c++;
	}

	*c = 0;

	return dest;
}

