/*
**	Command & Conquer Generals Zero Hour(tm)
**	Copyright 2025 TheSuperHackers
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

// Thread / synchronization compatibility shim for non-Windows platforms.
// Provides minimal stand-ins for the Win32 idioms the codebase depends on:
//   - GetCurrentThreadId / Sleep
//   - CRITICAL_SECTION + Initialize/Enter/Leave/DeleteCriticalSection
//   - WaitForSingleObject (mutex-only flavor used by the engine)
#pragma once
#include <pthread.h>
#include <unistd.h>
#include <cstdint>
#if defined(__APPLE__)
#include <atomic>
#include <os/lock.h>
#endif

inline uint64_t GetCurrentThreadId()
{
  // pthread_self() returns an opaque type. Cast through uintptr_t to expose
  // it as a stable numeric id; matches what the Win32 API returns by contract.
  return reinterpret_cast<uintptr_t>(pthread_self());
}

inline void Sleep(int ms)
{
  usleep(ms * 1000);
}

#if defined(__APPLE__)
// Rallypoint: CRITICAL_SECTION on macOS. A recursive pthread mutex never takes the fast path there (every lock and
// unlock went through _pthread_mutex_firstfit_lock_slow / unlock_slow), and the game takes one for every allocation
// and release of pool memory: about 6% of the game thread in a big battle. This is the usual recursive lock built on
// a plain one: the owner and a depth beside an os_unfair_lock, which is a single compare-and-swap when uncontended.
// Same meaning as Win32: the owning thread may enter again, initialise before use.
struct CRITICAL_SECTION
{
  os_unfair_lock lock;
  std::atomic<uintptr_t> owner;
  int depth;
};

inline void InitializeCriticalSection(CRITICAL_SECTION* cs)
{
  cs->lock = OS_UNFAIR_LOCK_INIT;
  cs->owner.store(0, std::memory_order_relaxed);
  cs->depth = 0;
}

inline void EnterCriticalSection(CRITICAL_SECTION* cs)
{
  const uintptr_t self = reinterpret_cast<uintptr_t>(pthread_self());
  if (cs->owner.load(std::memory_order_relaxed) == self)
  {
    ++cs->depth;
    return;
  }
  os_unfair_lock_lock(&cs->lock);
  cs->owner.store(self, std::memory_order_relaxed);
  cs->depth = 1;
}

inline void LeaveCriticalSection(CRITICAL_SECTION* cs)
{
  if (--cs->depth == 0)
  {
    cs->owner.store(0, std::memory_order_relaxed);
    os_unfair_lock_unlock(&cs->lock);
  }
}

inline void DeleteCriticalSection(CRITICAL_SECTION*)
{
}
#else
// CRITICAL_SECTION shim. Mirrors Win32 semantics: recursive locking is allowed,
// initialization is required before use.
struct CRITICAL_SECTION
{
  pthread_mutex_t mutex;
};

inline void InitializeCriticalSection(CRITICAL_SECTION* cs)
{
  pthread_mutexattr_t attr;
  pthread_mutexattr_init(&attr);
  pthread_mutexattr_settype(&attr, PTHREAD_MUTEX_RECURSIVE);
  pthread_mutex_init(&cs->mutex, &attr);
  pthread_mutexattr_destroy(&attr);
}

inline void EnterCriticalSection(CRITICAL_SECTION* cs)
{
  pthread_mutex_lock(&cs->mutex);
}

inline void LeaveCriticalSection(CRITICAL_SECTION* cs)
{
  pthread_mutex_unlock(&cs->mutex);
}

inline void DeleteCriticalSection(CRITICAL_SECTION* cs)
{
  pthread_mutex_destroy(&cs->mutex);
}
#endif

// Minimal WaitForSingleObject shim — only the "wait forever on a mutex" form
// is used by the engine. Real Win32 handles aren't faked here; callers that
// need event/semaphore semantics should be ported to pthread_cond_t directly.
#ifndef INFINITE
#define INFINITE 0xFFFFFFFFu
#endif
#ifndef WAIT_OBJECT_0
#define WAIT_OBJECT_0 0u
#endif

inline unsigned WaitForSingleObject(CRITICAL_SECTION* cs, unsigned /*timeout_ms*/)
{
  EnterCriticalSection(cs);
  return WAIT_OBJECT_0;
}
