// Deterministic math: the same results on every platform and compiler.
//
// The C library's sin/cos/atan2/... are allowed to differ in the last bit between Apple's libm, Microsoft's CRT and
// glibc, and lockstep multiplayer needs every machine to compute the *identical* float. These functions use only
// +, -, *, / and sqrt/floor/ldexp/frexp/fmod on doubles (all exactly specified by IEEE 754) with series whose
// coefficients are fixed here, so every machine gets the same bits as long as the compiler does not fuse a*b+c
// into one rounding (the macOS build passes -ffp-contract=off; x86 SSE2 never fuses). Accuracy is about 1e-15
// relative, well beyond what the game needs. The coefficients are exact Taylor terms (1/n!) and the constants were
// computed with 100-digit arithmetic and checked against fdlibm's published split of pi/2; do not edit them by hand.
#pragma once

#include <cmath>
#include <cstdint>
#include <cstring>
#if defined(_MSC_VER) && defined(_M_IX86)
#include <float.h>
#endif

namespace DetMath
{
namespace detail
{
	// The game sets the x87 unit to 24-bit precision (setFPMode), which is right for float arithmetic but turns every
	// double operation compiled to x87 instructions into a single-precision one: on 2026-10-26 the game logged
	// DetMath::sin(0x3F490FDB) = 0x3FE6A09E80000000 on Windows against 0x3FE6A09E6ECB41FE on macOS, and an AI-placed
	// building ended one ulp apart. Every double function below runs at 53-bit precision, then puts the setting back.
	// (Nothing happens where doubles are computed with SSE2 or on ARM.)
#if defined(_MSC_VER) && defined(_M_IX86)
	struct DoublePrecision
	{
		unsigned saved;
		bool changed;
		DoublePrecision() : saved(0), changed(false)
		{
			const unsigned cw = _controlfp(0, 0);
			if ((cw & _MCW_PC) != _PC_53)
			{
				saved = cw & _MCW_PC;
				_controlfp(_PC_53, _MCW_PC);
				changed = true;
			}
		}
		~DoublePrecision() { if (changed) _controlfp(saved, _MCW_PC); }
	};
#else
	struct DoublePrecision { DoublePrecision() {} };
#endif

	// Plain helpers instead of std::isinf & co: some platform headers define those (and PI) as macros.
	inline bool isNaN(double x) { return x != x; }
	inline bool isInf(double x) { return x > 1.7976931348623157e308 || x < -1.7976931348623157e308; }
	inline bool signBit(double x)
	{
		uint64_t b;
		std::memcpy(&b, &x, sizeof b);
		return (b >> 63) != 0;
	}
	inline double fromBits(uint64_t b)
	{
		double d;
		std::memcpy(&d, &b, sizeof d);
		return d;
	}
	inline double quietNaN() { return fromBits(0x7ff8000000000000ull); }
	inline double posInf() { return fromBits(0x7ff0000000000000ull); }

	static const double K_PI       = 3.141592653589793;
	static const double K_PIO2     = 1.5707963267948966;
	static const double K_INV_PIO2 = 0.6366197723675814;
	// pi/2 in four pieces of 33 bits each, so k * piece is exact for |k| < 2^20.
	static const double K_PIO2_1   = 1.5707963267341256;
	static const double K_PIO2_2   = 6.077100506303966e-11;
	static const double K_PIO2_3   = 2.0222662487111665e-21;
	static const double K_PIO2_4   = 8.4784276603689e-32;
	static const double K_INV_LN2  = 1.4426950408889634;
	static const double K_LN2_HI   = 0.6931471803691238;
	static const double K_LN2_LO   = 1.9082149292705877e-10;

	// sin(x) = x + x^3*kSinTerms[0] + ... for |x| <= pi/4 (Taylor: 1/n! with alternating signs).
	inline double sinKernel(double x)
	{
	static const double kSinTerms[] = {
		-0.16666666666666666,
		0.008333333333333333,
		-0.0001984126984126984,
		2.7557319223985893e-06,
		-2.505210838544172e-08,
		1.6059043836821613e-10,
		-7.647163731819816e-13,
		2.8114572543455206e-15,
		-8.22063524662433e-18,
		1.9572941063391263e-20,
		-3.868170170630684e-23,
		6.446950284384474e-26,
		-9.183689863795546e-29 };
		const double z = x * x;
		double p = kSinTerms[11];
		for (int i = 10; i >= 0; --i)
			p = kSinTerms[i] + z * p;
		return x + x * z * p;
	}

	// cos(x) = 1 + x^2*kCosTerms[0] + ... for |x| <= pi/4.
	inline double cosKernel(double x)
	{
	static const double kCosTerms[] = {
		-0.5,
		0.041666666666666664,
		-0.001388888888888889,
		2.48015873015873e-05,
		-2.755731922398589e-07,
		2.08767569878681e-09,
		-1.1470745597729725e-11,
		4.779477332387385e-14,
		-1.5619206968586225e-16,
		4.110317623312165e-19,
		-8.896791392450574e-22,
		1.6117375710961184e-24,
		-2.4795962632247976e-27 };
		const double z = x * x;
		double p = kCosTerms[12];
		for (int i = 11; i >= 0; --i)
			p = kCosTerms[i] + z * p;
		return 1.0 + z * p;
	}

	// x = k * pi/2 + r with |r| <= ~pi/4. Returns k mod 4 (0..3) and r.
	inline int reduce(double x, double &r)
	{
		if (std::fabs(x) > 1.0e6)
			x = std::fmod(x, 2.0 * K_PI); // exact; keeps k small enough for the exact products below
		const double k = std::floor(x * K_INV_PIO2 + 0.5);
		r = x - k * K_PIO2_1;
		r = r - k * K_PIO2_2;
		r = r - k * K_PIO2_3;
		r = r - k * K_PIO2_4;
		const double q = k - 4.0 * std::floor(k * 0.25);
		return (int)q;
	}

	// atan for 0 <= x <= 1, by halving the angle twice then a short series.
	inline double atanUnit(double x)
	{
	static const double kAtanTerms[] = {
		-0.3333333333333333,
		0.2,
		-0.14285714285714285,
		0.1111111111111111,
		-0.09090909090909091,
		0.07692307692307693,
		-0.06666666666666667,
		0.058823529411764705,
		-0.05263157894736842,
		0.047619047619047616,
		-0.043478260869565216,
		0.04 };
		double t = x / (1.0 + std::sqrt(1.0 + x * x));
		t = t / (1.0 + std::sqrt(1.0 + t * t)); // tan(angle / 4)
		const double z = t * t;
		double p = kAtanTerms[11];
		for (int i = 10; i >= 0; --i)
			p = kAtanTerms[i] + z * p;
		return 4.0 * (t + t * z * p);
	}
}

inline double sin(double x)
{
	detail::DoublePrecision precision;
	if (x != x || detail::isInf(x)) return detail::quietNaN();
	double r;
	const int q = detail::reduce(x, r);
	switch (q)
	{
	case 0: return detail::sinKernel(r);
	case 1: return detail::cosKernel(r);
	case 2: return -detail::sinKernel(r);
	default: return -detail::cosKernel(r);
	}
}

inline double cos(double x)
{
	detail::DoublePrecision precision;
	if (x != x || detail::isInf(x)) return detail::quietNaN();
	double r;
	const int q = detail::reduce(x, r);
	switch (q)
	{
	case 0: return detail::cosKernel(r);
	case 1: return -detail::sinKernel(r);
	case 2: return -detail::cosKernel(r);
	default: return detail::sinKernel(r);
	}
}

inline double tan(double x)
{
	detail::DoublePrecision precision;
	if (x != x || detail::isInf(x)) return detail::quietNaN();
	double r;
	const int q = detail::reduce(x, r);
	const double s = detail::sinKernel(r), c = detail::cosKernel(r);
	return (q & 1) ? -c / s : s / c;
}

inline double atan(double x)
{
	detail::DoublePrecision precision;
	if (x != x) return x;
	const double ax = std::fabs(x);
	double a;
	if (detail::isInf(ax))
		a = detail::K_PIO2;
	else if (ax > 1.0)
		a = detail::K_PIO2 - detail::atanUnit(1.0 / ax);
	else
		a = detail::atanUnit(ax);
	return x < 0.0 ? -a : a;
}

inline double atan2(double y, double x)
{
	detail::DoublePrecision precision;
	if (x != x || y != y) return detail::quietNaN();
	if (y == 0.0)
		return detail::signBit(x) ? (detail::signBit(y) ? -detail::K_PI : detail::K_PI) : y;
	if (x == 0.0)
		return y > 0.0 ? detail::K_PIO2 : -detail::K_PIO2;
	if (detail::isInf(x))
	{
		if (detail::isInf(y))
		{
			const double q = x > 0.0 ? detail::K_PI * 0.25 : detail::K_PI * 0.75;
			return y > 0.0 ? q : -q;
		}
		return x > 0.0 ? (y > 0.0 ? 0.0 : -0.0) : (y > 0.0 ? detail::K_PI : -detail::K_PI);
	}
	if (detail::isInf(y))
		return y > 0.0 ? detail::K_PIO2 : -detail::K_PIO2;
	const double a = atan(std::fabs(y / x));
	if (x > 0.0)
		return y > 0.0 ? a : -a;
	return y > 0.0 ? detail::K_PI - a : -(detail::K_PI - a);
}

inline double asin(double x)
{
	detail::DoublePrecision precision;
	if (x != x || std::fabs(x) > 1.0) return detail::quietNaN();
	if (x == 1.0) return detail::K_PIO2;
	if (x == -1.0) return -detail::K_PIO2;
	return atan(x / std::sqrt((1.0 - x) * (1.0 + x)));
}

inline double acos(double x)
{
	detail::DoublePrecision precision;
	if (x != x || std::fabs(x) > 1.0) return detail::quietNaN();
	return atan2(std::sqrt((1.0 - x) * (1.0 + x)), x);
}

inline double exp(double x)
{
	detail::DoublePrecision precision;
	if (x != x) return x;
	if (x > 709.0) return detail::posInf();
	if (x < -745.0) return 0.0;
	static const double kExpTerms[] = {
		0.5,
		0.16666666666666666,
		0.041666666666666664,
		0.008333333333333333,
		0.001388888888888889,
		0.0001984126984126984,
		2.48015873015873e-05,
		2.7557319223985893e-06,
		2.755731922398589e-07,
		2.505210838544172e-08,
		2.08767569878681e-09,
		1.6059043836821613e-10,
		1.1470745597729725e-11,
		7.647163731819816e-13,
		4.779477332387385e-14,
		2.8114572543455206e-15,
		1.5619206968586225e-16,
		8.22063524662433e-18,
		4.110317623312165e-19 };
	const double k = std::floor(x * detail::K_INV_LN2 + 0.5);
	const double r = (x - k * detail::K_LN2_HI) - k * detail::K_LN2_LO;
	double p = kExpTerms[18];
	for (int i = 17; i >= 0; --i)
		p = kExpTerms[i] + r * p;
	return std::ldexp(1.0 + r + r * r * p, (int)k);
}

inline double log(double x)
{
	detail::DoublePrecision precision;
	if (x != x) return x;
	if (x < 0.0) return detail::quietNaN();
	if (x == 0.0) return -detail::posInf();
	if (detail::isInf(x)) return x;
	static const double kLogTerms[] = {
		0.3333333333333333,
		0.2,
		0.14285714285714285,
		0.1111111111111111,
		0.09090909090909091,
		0.07692307692307693,
		0.06666666666666667,
		0.058823529411764705,
		0.05263157894736842,
		0.047619047619047616,
		0.043478260869565216,
		0.04,
		0.037037037037037035 };
	int e;
	double m = std::frexp(x, &e); // x = m * 2^e, m in [0.5, 1)
	if (m < 0.70710678118654752440)
	{
		m *= 2.0;
		--e;
	}
	const double f = (m - 1.0) / (m + 1.0);
	const double s = f * f;
	double p = kLogTerms[11];
	for (int i = 10; i >= 0; --i)
		p = kLogTerms[i] + s * p;
	const double series = 2.0 * (f + f * s * p);
	return (double)e * detail::K_LN2_HI + ((double)e * detail::K_LN2_LO + series);
}

inline double pow(double x, double y)
{
	detail::DoublePrecision precision;
	if (y == 0.0 || x == 1.0) return 1.0;
	if (x != x || y != y) return detail::quietNaN();
	if (y == 2.0) return x * x; // the game's own use: distances squared
	if (y == 1.0) return x;
	if (x == 0.0) return y > 0.0 ? 0.0 : detail::posInf();
	bool negative = false;
	if (x < 0.0)
	{
		if (y != std::floor(y)) return detail::quietNaN();
		negative = std::fmod(std::fabs(y), 2.0) == 1.0;
		x = -x;
	}
	const double r = exp(y * log(x));
	return negative ? -r : r;
}

// Sine and cosine of a float with integer arithmetic only. On 2026-10-26 a Mac and a Windows PC (both running the
// double-precision functions above) stored a different last bit for the rotation of 33 map objects: Windows returned
// sin(0x3F490FDB) = 0x3F3504F4 where the correctly rounded value, and macOS, give 0x3F3504F3. Nothing in the
// double-precision path should be able to do that, and the cause on the Windows side was not found; integers cannot
// be affected by the compiler's floating-point choices, so the game's float sin and cos use them. The angle is Q52,
// the series Q62 (signed 64-bit; products go through a portable 128-bit multiply). Accurate to about 2 float ulps for |x| < 1024.
namespace detail
{
	inline std::uint64_t mulHigh(std::uint64_t a, std::uint64_t b, std::uint64_t *lo)
	{
		const std::uint64_t a0 = a & 0xffffffffull, a1 = a >> 32, b0 = b & 0xffffffffull, b1 = b >> 32;
		const std::uint64_t p00 = a0 * b0, p01 = a0 * b1, p10 = a1 * b0, p11 = a1 * b1;
		const std::uint64_t mid = (p00 >> 32) + (p01 & 0xffffffffull) + (p10 & 0xffffffffull);
		*lo = (mid << 32) | (p00 & 0xffffffffull);
		return p11 + (p01 >> 32) + (p10 >> 32) + (mid >> 32);
	}
	// (a * b) >> 62, rounded toward zero
	inline std::int64_t mulQ62(std::int64_t a, std::int64_t b)
	{
		const bool neg = (a < 0) != (b < 0);
		const std::uint64_t ua = a < 0 ? 0 - (std::uint64_t)a : (std::uint64_t)a, ub = b < 0 ? 0 - (std::uint64_t)b : (std::uint64_t)b;
		std::uint64_t lo;
		const std::uint64_t hi = mulHigh(ua, ub, &lo);
		const std::uint64_t r = (hi << 2) | (lo >> 62);
		return neg ? 0 - (std::int64_t)r : (std::int64_t)r;
	}
	// sin and cos of r, |r| <= ~0.8, as Q62: Taylor series with the exact 1/n! constants (round(2^62 / n!)).
	inline void sinCosQ62(std::int64_t r, std::int64_t *s, std::int64_t *c)
	{
		static const std::int64_t kInvFact[16] = {
			4611686018427387904ll, 4611686018427387904ll, 2305843009213693952ll, 768614336404564651ll,
			192153584101141163ll, 38430716820228233ll, 6405119470038039ll, 915017067148291ll,
			114377133393536ll, 12708570377060ll, 1270857037706ll, 115532457973ll,
			9627704831ll, 740592679ll, 52899477ll, 3526632ll };
		const std::int64_t z = mulQ62(r, r);
		std::int64_t ps = kInvFact[15], pc = kInvFact[14];
		for (int n = 13; n >= 1; n -= 2) ps = kInvFact[n] - mulQ62(z, ps);
		for (int n = 12; n >= 0; n -= 2) pc = kInvFact[n] - mulQ62(z, pc);
		*s = mulQ62(r, ps);
		*c = pc;
	}
	inline float q62ToFloat(std::int64_t v)
	{
		static const float kTwoPowMinus62 = 2.168404344971009e-19f; // exactly 2^-62
		return (float)v * kTwoPowMinus62;
	}
	// Sine and cosine of x; false when x is not handled here (NaN, infinity, |x| >= 1024) and the caller falls back.
	inline bool sinCosFloat(float x, float *sOut, float *cOut)
	{
		std::uint32_t bits;
		std::memcpy(&bits, &x, 4);
		const bool negative = (bits >> 31) != 0;
		const int e = (int)((bits >> 23) & 0xff);
		if (e == 0xff || e >= 127 + 10) return false;
		if (e < 115) // |x| < 2^-12, zero or denormal: sin(x) = x and cos(x) = 1 to within 3e-8
		{
			*sOut = e == 0 ? 0.0f : x;
			*cOut = 1.0f;
			return true;
		}
		const std::uint64_t m = (std::uint64_t)((bits & 0x7fffff) | 0x800000); // |x| = m * 2^(e - 150)
		const std::uint64_t a = m << (e - 150 + 52);                           // |x| as Q52; the shift is >= 17
		std::uint64_t lo;
		const std::uint64_t hi = mulHigh(a, 11743562013128004906ull, &lo);            // |x| * (2/pi) * 2^116 as hi:lo
		const std::int64_t k = (std::int64_t)((hi + (1ull << 51)) >> 52);      // the nearest multiple of pi/2
		const std::int64_t r52 = (std::int64_t)a - k * 7074237752028440ll;       // the remainder, Q52
		std::int64_t s, c;
		sinCosQ62(r52 * 1024, &s, &c);
		std::int64_t sv, cv;
		switch (k & 3)
		{
		case 0: sv = s; cv = c; break;
		case 1: sv = c; cv = -s; break;
		case 2: sv = -s; cv = -c; break;
		default: sv = -c; cv = s; break;
		}
		if (negative) sv = -sv;
		*sOut = q62ToFloat(sv);
		*cOut = q62ToFloat(cv);
		return true;
	}
}

// The float flavours the engine calls: sin and cos by integers (above), the rest in double rounded once.
inline float sinf(float x)  { float s, c; return detail::sinCosFloat(x, &s, &c) ? s : (float)sin((double)x); }
inline float cosf(float x)  { float s, c; return detail::sinCosFloat(x, &s, &c) ? c : (float)cos((double)x); }
inline float tanf(float x)  { return (float)tan((double)x); }
inline float asinf(float x) { return (float)asin((double)x); }
inline float acosf(float x) { return (float)acos((double)x); }
inline float atanf(float x) { return (float)atan((double)x); }
inline float atan2f(float y, float x) { return (float)atan2((double)y, (double)x); }
inline float expf(float x)  { return (float)exp((double)x); }
inline float logf(float x)  { return (float)log((double)x); }
inline float powf(float x, float y) { return (float)pow((double)x, (double)y); }
}
