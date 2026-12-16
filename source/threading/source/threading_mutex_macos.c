/*
 *	Abstract Data Type Library by Parra Studios
 *	A abstract data type library providing generic containers.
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

#include <threading/threading_mutex.h>

#include <string.h>

int threading_mutex_initialize(struct threading_mutex_type *m)
{
	memset(&m->impl, 0, sizeof(os_unfair_lock));

	return 0;
}

int threading_mutex_lock(struct threading_mutex_type *m)
{
	os_unfair_lock_lock(&m->impl);

	return 0;
}

int threading_mutex_try_lock(struct threading_mutex_type *m)
{
	if (os_unfair_lock_trylock(&m->impl) == false)
	{
		return 1;
	}

	return 0;
}

int threading_mutex_unlock(struct threading_mutex_type *m)
{
	os_unfair_lock_unlock(&m->impl);

	return 0;
}

int threading_mutex_destroy(struct threading_mutex_type *m)
{
	(void)m;
	return 0;
}
