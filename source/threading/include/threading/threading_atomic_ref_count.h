/*
 *	Thrading Library by Parra Studios
 *	A threading library providing utilities for lock-free data structures and more.
 *
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	Licensed under the Apache License, Version 2.0 (the "License");
 *	you may not use this file except in compliance with the License.
 *	You may obtain a copy of the License at
 *
 *		http://www.apache.org/licenses/LICENSE-2.0
 *
 *	Unless required by applicable law or agreed to in writing, software
 *	distributed under the License is distributed on an "AS IS" BASIS,
 *	WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 *	See the License for the specific language governing permissions and
 *	limitations under the License.
 *
 */

#ifndef THREADING_ATOMIC_REF_COUNT_H
#define THREADING_ATOMIC_REF_COUNT_H

/* -- Headers -- */

#include <threading/threading_api.h>

#include <threading/threading_atomic.h>

#if defined(__THREAD_SANITIZER__)
	#include <threading/threading_mutex.h>
#endif

#ifdef __cplusplus
extern "C" {
#endif

/* -- Headers -- */

#include <stdint.h>

/* -- Definitions -- */

#define THREADING_ATOMIC_REF_COUNT_MAX UINTMAX_MAX
#define THREADING_ATOMIC_REF_COUNT_MIN 0

/* -- Member Data -- */

struct threading_atomic_ref_count_type
{
#if defined(__THREAD_SANITIZER__)
	uintmax_t count;
	struct threading_mutex_type m;
#else
	atomic_uintmax_t count;
#endif
};

/* -- Methods -- */

static inline void threading_atomic_ref_count_store(struct threading_atomic_ref_count_type *ref, uintmax_t v)
{
#if defined(__THREAD_SANITIZER__)
	threading_mutex_store(&ref->m, &ref->count, &v, sizeof(uintmax_t));
#else
	atomic_store(&ref->count, v);
#endif
}

static inline void threading_atomic_ref_count_initialize(struct threading_atomic_ref_count_type *ref)
{
#if defined(__THREAD_SANITIZER__)
	uintmax_t init = THREADING_ATOMIC_REF_COUNT_MIN;

	threading_mutex_initialize(&ref->m);

	threading_mutex_store(&ref->m, &ref->count, &init, sizeof(uintmax_t));
#else
	threading_atomic_ref_count_store(ref, THREADING_ATOMIC_REF_COUNT_MIN);
#endif
}

static inline uintmax_t threading_atomic_ref_count_load(struct threading_atomic_ref_count_type *ref)
{
#if defined(__THREAD_SANITIZER__)
	uintmax_t result = 0;

	threading_mutex_store(&ref->m, &result, &ref->count, sizeof(uintmax_t));

	return result;
#else
	return atomic_load_explicit(&ref->count, memory_order_relaxed);
#endif
}

static inline int threading_atomic_ref_count_increment(struct threading_atomic_ref_count_type *ref)
{
#if defined(__THREAD_SANITIZER__)
	int result = 0;

	threading_mutex_lock(&ref->m);
	{
		if (ref->count == THREADING_ATOMIC_REF_COUNT_MAX)
		{
			result = 1;
		}
		else
		{
			++ref->count;
		}
	}
	threading_mutex_unlock(&ref->m);

	return result;
#else
	uintmax_t count = atomic_load_explicit(&ref->count, memory_order_relaxed);

	/* The check and the increment must be a single atomic operation, otherwise the counter can overflow */
	do
	{
		if (count == THREADING_ATOMIC_REF_COUNT_MAX)
		{
			return 1;
		}
	} while (!atomic_compare_exchange_weak_explicit(&ref->count, &count, count + 1, memory_order_relaxed, memory_order_relaxed));

	return 0;
#endif
}

static inline uintmax_t threading_atomic_ref_count_fetch_decrement(struct threading_atomic_ref_count_type *ref)
{
#if defined(__THREAD_SANITIZER__)
	uintmax_t count;

	threading_mutex_lock(&ref->m);
	{
		count = ref->count;

		if (count != THREADING_ATOMIC_REF_COUNT_MIN)
		{
			--ref->count;
		}
	}
	threading_mutex_unlock(&ref->m);

	return count;
#else
	uintmax_t count = atomic_load_explicit(&ref->count, memory_order_relaxed);

	do
	{
		if (count == THREADING_ATOMIC_REF_COUNT_MIN)
		{
			return count;
		}
	} while (!atomic_compare_exchange_weak_explicit(&ref->count, &count, count - 1, memory_order_release, memory_order_relaxed));

	if (count == THREADING_ATOMIC_REF_COUNT_MIN + 1)
	{
		atomic_thread_fence(memory_order_acquire);
	}

	return count;
#endif
}

static inline int threading_atomic_ref_count_decrement(struct threading_atomic_ref_count_type *ref)
{
	return threading_atomic_ref_count_fetch_decrement(ref) == THREADING_ATOMIC_REF_COUNT_MIN;
}

static inline void threading_atomic_ref_count_destroy(struct threading_atomic_ref_count_type *ref)
{
#if defined(__THREAD_SANITIZER__)
	threading_mutex_destroy(&ref->m);
#else
	(void)ref;
#endif
}

#ifdef __cplusplus
}
#endif

#endif  /* THREADING_ATOMIC_REF_COUNT_H */