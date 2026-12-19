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

#include <adt/adt_trie.h>
#include <adt/adt_vector.h>

#include <log/log.h>

#include <cstdio>

#include <cstring>

class adt_trie_test : public testing::Test
{
public:
};

int trie_iterator_cb_print(struct trie_type *t, trie_key key, trie_value value, trie_cb_iterate_args args)
{
	(void)args;

	if (t != NULL && key != NULL && value != NULL)
	{
		const char *key_str = reinterpret_cast<const char *>(key);
		const char *value_str = reinterpret_cast<const char *>(value);

		log_write("metacall", LOG_LEVEL_DEBUG, "%s : %s", key_str, value_str);

		return 0;
	}

	return 1;
}

int trie_iterator_cb_clear(struct trie_type *t, trie_key key, trie_value value, trie_cb_iterate_args args)
{
	(void)args;

	if (t != NULL && key != NULL && value != NULL)
	{
		free(key);

		free(value);

		return 0;
	}

	return 1;
}

TEST_F(adt_trie_test, DefaultConstructor)
{
	EXPECT_EQ((int)0, (int)log_configure("metacall",
						  log_policy_format_text(),
						  log_policy_schedule_sync(),
						  log_policy_storage_sequential(),
						  log_policy_stream_stdio(stdout)));

	size_t iterator;

	static const char *keys_str[] = {
		"this", "is", "a", "path"
	};

	static const char *values_str[] = {
		"these", "are", "the", "values"
	};

	struct trie_type *t = trie_create(&hash_callback_str, &comparable_callback_str);

	struct vector_type *keys = vector_create(sizeof(trie_key));

	struct vector_type *keys_copy = NULL;

	struct vector_type *prefixes = vector_create(sizeof(trie_key));

	struct trie_type *suffix_trie = NULL;

	trie_key *last_prefix;

	size_t keys_size = sizeof(keys_str) / sizeof(keys_str[0]);

	for (iterator = 0; iterator < keys_size; ++iterator)
	{
		size_t key_size = strlen(keys_str[iterator]) + 1;
		size_t value_size = strlen(values_str[iterator]) + 1;

		trie_key key = malloc(key_size);
		trie_value value = malloc(value_size);

		memcpy(key, keys_str[iterator], key_size);
		memcpy(value, values_str[iterator], value_size);

		vector_push_back(keys, &key);

		EXPECT_EQ((int)0, (int)trie_insert(t, keys, value));
	}

	keys_copy = vector_copy(keys);

	for (iterator = 0; iterator < keys_size; ++iterator)
	{
		trie_value value = trie_get(t, keys_copy);

		const char *value_str = reinterpret_cast<const char *>(value);

		log_write("metacall", LOG_LEVEL_DEBUG, "%" PRIuS " -> %s", iterator, value_str);

		EXPECT_STREQ(values_str[keys_size - iterator - 1], value_str);

		vector_pop_back(keys_copy);
	}

	vector_destroy(keys_copy);

	last_prefix = reinterpret_cast<trie_key *>(vector_back(keys));

	EXPECT_EQ((int)0, (int)trie_prefixes(t, *last_prefix, prefixes));

	log_write("metacall", LOG_LEVEL_DEBUG, "cannonical path: ");

	for (iterator = 0; iterator < vector_size(prefixes); ++iterator)
	{
		trie_key *key = reinterpret_cast<trie_key *>(vector_at(prefixes, iterator));

		const char *key_str = reinterpret_cast<const char *>(*key);

		log_write("metacall", LOG_LEVEL_DEBUG, "%s/", key_str);

		EXPECT_STREQ(keys_str[iterator], key_str);
	}

	vector_pop_back(keys);

	last_prefix = reinterpret_cast<trie_key *>(vector_back(keys));

	suffix_trie = trie_suffixes(t, *last_prefix);

	trie_iterate(t, &trie_iterator_cb_print, NULL);

	trie_iterate(suffix_trie, &trie_iterator_cb_print, NULL);

	trie_iterate(t, &trie_iterator_cb_clear, NULL);

	vector_destroy(prefixes);

	vector_destroy(keys);

	trie_destroy(suffix_trie);

	trie_destroy(t);
}

TEST_F(adt_trie_test, NodeListGrowthInsert)
{
	struct trie_type *t = trie_create(&hash_callback_str, &comparable_callback_str);

	ASSERT_NE(t, nullptr);

	trie_key shared_root = strdup("root");
	trie_key shared_mid = strdup("mid");

	const size_t leaf_count = 128;

	trie_key *leaf_keys = reinterpret_cast<trie_key *>(malloc(leaf_count * sizeof(trie_key)));

	ASSERT_NE(leaf_keys, nullptr);

	for (size_t i = 0; i < leaf_count; ++i)
	{
		struct vector_type *keys = vector_create(sizeof(trie_key));

		char leaf[32];

		snprintf(leaf, sizeof(leaf), "leaf_%zu", i);

		leaf_keys[i] = strdup(leaf);

		trie_key path[3] = { shared_root, shared_mid, leaf_keys[i] };

		for (size_t j = 0; j < 3; ++j)
		{
			vector_push_back(keys, &path[j]);
		}

		EXPECT_EQ(0, trie_insert(t, keys, leaf_keys[i]));

		vector_destroy(keys);
	}

	EXPECT_EQ(leaf_count + 2, trie_size(t));

	for (size_t i = 0; i < leaf_count; i += 32)
	{
		struct vector_type *keys = vector_create(sizeof(trie_key));

		trie_key path[3] = { shared_root, shared_mid, leaf_keys[i] };

		for (size_t j = 0; j < 3; ++j)
		{
			vector_push_back(keys, &path[j]);
		}

		trie_value value = trie_get(t, keys);

		ASSERT_NE(value, nullptr);
		EXPECT_STREQ(reinterpret_cast<const char *>(leaf_keys[i]), reinterpret_cast<const char *>(value));

		vector_destroy(keys);
	}

	for (size_t i = 0; i < leaf_count; ++i)
	{
		free(leaf_keys[i]);
	}

	free(leaf_keys);
	free(shared_root);
	free(shared_mid);

	trie_destroy(t);
}
