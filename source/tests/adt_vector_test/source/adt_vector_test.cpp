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

#include <adt/adt_vector.h>

#include <vector>

class adt_vector_test : public testing::Test
{
public:
};

TEST_F(adt_vector_test, DefaultConstructor)
{
	static const size_t capacity = 50;

	struct vector_type *v = vector_create_reserve_type(size_t, capacity);

	ASSERT_EQ((size_t)vector_type_size(v), (size_t)sizeof(size_t));
	ASSERT_EQ((size_t)vector_size(v), (size_t)0);

	for (size_t i = 0; i < capacity; ++i)
	{
		vector_push_back_var(v, i);
	}

	ASSERT_EQ((size_t)vector_size(v), (size_t)capacity);

	for (size_t i = 0; i < capacity; ++i)
	{
		size_t current = vector_at_type(v, i, size_t);

		ASSERT_EQ((size_t)current, (size_t)i);
	}

	vector_destroy(v);
}

static struct vector_type *insert_empty_create_sequence()
{
	struct vector_type *v = vector_create_type(size_t);

	for (size_t i = 0; i < 4; ++i)
	{
		vector_push_back_var(v, i);
	}

	return v;
}

TEST_F(adt_vector_test, InsertEmptyAtFront)
{
	// 0 1 2 3 -> insert at 0 -> 0 0 1 2 3
	struct vector_type *v = insert_empty_create_sequence();

	vector_insert_empty(v, 0);

	ASSERT_EQ((size_t)vector_size(v), (size_t)5);
	ASSERT_EQ((size_t)vector_at_type(v, 0, size_t), (size_t)0);
	ASSERT_EQ((size_t)vector_at_type(v, 1, size_t), (size_t)0);
	ASSERT_EQ((size_t)vector_at_type(v, 2, size_t), (size_t)1);
	ASSERT_EQ((size_t)vector_at_type(v, 3, size_t), (size_t)2);
	ASSERT_EQ((size_t)vector_at_type(v, 4, size_t), (size_t)3);

	vector_destroy(v);
}

TEST_F(adt_vector_test, InsertEmptyAtMiddle)
{
	// 0 1 2 3 -> insert at 1 -> 0 1 1 2 3
	struct vector_type *v = insert_empty_create_sequence();

	vector_insert_empty(v, 1);

	ASSERT_EQ((size_t)vector_size(v), (size_t)5);
	ASSERT_EQ((size_t)vector_at_type(v, 0, size_t), (size_t)0);
	ASSERT_EQ((size_t)vector_at_type(v, 1, size_t), (size_t)1);
	ASSERT_EQ((size_t)vector_at_type(v, 2, size_t), (size_t)1);
	ASSERT_EQ((size_t)vector_at_type(v, 3, size_t), (size_t)2);
	ASSERT_EQ((size_t)vector_at_type(v, 4, size_t), (size_t)3);

	vector_destroy(v);
}

TEST_F(adt_vector_test, InsertEmptyAtEnd)
{
	// 0 1 2 3 -> insert at 4 -> 0 1 2 3 X (nothing to move, last slot uninitialized)
	struct vector_type *v = insert_empty_create_sequence();

	vector_insert_empty(v, 4);

	ASSERT_EQ((size_t)vector_size(v), (size_t)5);
	ASSERT_EQ((size_t)vector_at_type(v, 0, size_t), (size_t)0);
	ASSERT_EQ((size_t)vector_at_type(v, 1, size_t), (size_t)1);
	ASSERT_EQ((size_t)vector_at_type(v, 2, size_t), (size_t)2);
	ASSERT_EQ((size_t)vector_at_type(v, 3, size_t), (size_t)3);

	vector_destroy(v);
}

TEST_F(adt_vector_test, InsertFromSameVector)
{
	struct vector_type *v = insert_empty_create_sequence();

	vector_insert(v, 0, vector_at(v, 2));

	EXPECT_EQ((size_t)2, vector_at_type(v, 0, size_t));
	EXPECT_EQ((size_t)2, vector_at_type(v, 3, size_t));
	vector_destroy(v);
}

TEST_F(adt_vector_test, InsertFromSameVectorAtEveryPosition)
{
	size_t cases = 0;
	size_t mismatches = 0;

	// Sizes 16 and 32 fill the vector, so inserting one more element grows it.
	for (int size = 1; size <= 33; ++size)
	{
		for (int position = 0; position <= size; ++position)
		{
			for (int source = 0; source < size; ++source)
			{
				struct vector_type *v = vector_create_type(int);
				ASSERT_NE(nullptr, v);

				std::vector<int> expected;
				for (int i = 0; i < size; ++i)
				{
					vector_push_back_var(v, i);
					expected.push_back(i);
				}

				expected.insert(expected.begin() + position, source);
				vector_insert(v, position, vector_at(v, source));

				const int *data = static_cast<const int *>(vector_front(v));
				const std::vector<int> actual(data, data + vector_size(v));
				vector_destroy(v);

				++cases;
				if (actual != expected)
				{
					// Count every mismatch but only print the first example.
					if (++mismatches == 1)
					{
						EXPECT_EQ(expected, actual) << "size=" << size << ", position=" << position << ", source=" << source;
					}
				}
			}
		}
	}

	EXPECT_EQ(0u, mismatches) << "out of " << cases << " insertions";
}

TEST_F(adt_vector_test, RemoveKeepsCapacity)
{
	// 0 .. 15 fills the minimum capacity, removing must not grow it
	struct vector_type *v = vector_create_type(size_t);

	for (size_t i = 0; i < 16; ++i)
	{
		vector_push_back_var(v, i);
	}

	ASSERT_EQ((size_t)vector_capacity(v), (size_t)16);

	vector_pop_back(v);

	ASSERT_EQ((size_t)vector_size(v), (size_t)15);
	ASSERT_EQ((size_t)vector_capacity(v), (size_t)16);

	vector_pop_front(v);

	ASSERT_EQ((size_t)vector_size(v), (size_t)14);
	ASSERT_EQ((size_t)vector_capacity(v), (size_t)16);

	vector_erase(v, 0);

	ASSERT_EQ((size_t)vector_size(v), (size_t)13);
	ASSERT_EQ((size_t)vector_capacity(v), (size_t)16);
	ASSERT_EQ((size_t)vector_at_type(v, 0, size_t), (size_t)2);
	ASSERT_EQ((size_t)vector_back_type(v, size_t), (size_t)14);

	vector_destroy(v);
}

TEST_F(adt_vector_test, RemoveShrinksCapacity)
{
	// 0 .. 63, capacity only shrinks once size drops below capacity / 8
	struct vector_type *v = vector_create_reserve_type(size_t, 64);

	for (size_t i = 0; i < 64; ++i)
	{
		vector_push_back_var(v, i);
	}

	while (vector_size(v) > 8)
	{
		vector_pop_back(v);
	}

	ASSERT_EQ((size_t)vector_capacity(v), (size_t)64);

	vector_pop_back(v);

	ASSERT_EQ((size_t)vector_size(v), (size_t)7);
	ASSERT_EQ((size_t)vector_capacity(v), (size_t)16);

	for (size_t i = 0; i < 7; ++i)
	{
		ASSERT_EQ((size_t)vector_at_type(v, i, size_t), (size_t)i);
	}

	vector_destroy(v);
}
