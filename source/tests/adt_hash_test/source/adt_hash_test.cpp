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

#include <gtest/gtest.h>

#include <adt/adt_hash.h>

TEST(adt_hash, str_first_char_contributes)
{
	/* Strings differing only in byte 0 must not collide */
	EXPECT_NE(hash_callback_str((hash_key) "abc"), hash_callback_str((hash_key) "xbc"));
	EXPECT_NE(hash_callback_str((hash_key) "metacall"), hash_callback_str((hash_key) "detacall"));
}

TEST(adt_hash, str_single_char_not_all_equal)
{
	/* Every 1-char string must not hash to the same value */
	hash a = hash_callback_str((hash_key) "a");
	hash b = hash_callback_str((hash_key) "b");
	hash z = hash_callback_str((hash_key) "z");

	EXPECT_NE(a, b);
	EXPECT_NE(a, z);
	EXPECT_NE(b, z);
}
