/*
 *	Threading Library by Parra Studios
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

/* -- Headers -- */

#include <threading/threading_thread.h>

int threading_thread_create(struct threading_thread_type *thread, threading_thread_routine routine, void *arg)
{
	return pthread_create(&thread->handle, NULL, routine, arg);
}

int threading_thread_join(struct threading_thread_type *thread, void **result)
{
	return pthread_join(thread->handle, result);
}

int threading_thread_detach(struct threading_thread_type *thread)
{
	return pthread_detach(thread->handle);
}

threading_thread_id threading_thread_self(void)
{
	return pthread_self();
}

void threading_thread_destroy(struct threading_thread_type *thread)
{
	/* Nothing to do here, pthread_join already reclaims all the resources
	of the thread and pthread_detach must not be followed by a destroy */
	(void)thread;
}
