/*
 *	Reflect Library by Parra Studios
 *	A library for provide reflection and metadata representation.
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

#ifndef REFLECT_VALUE_TYPE_H
#define REFLECT_VALUE_TYPE_H

/* -- Headers -- */

#include <reflect/reflect_api.h>

#include <reflect/reflect_class.h>
#include <reflect/reflect_exception.h>
#include <reflect/reflect_function.h>
#include <reflect/reflect_future.h>
#include <reflect/reflect_object.h>
#include <reflect/reflect_template.h>
#include <reflect/reflect_throwable.h>
#include <reflect/reflect_type_id.h>
#include <reflect/reflect_value.h>
#include <reflect/reflect_value_type_cast.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Methods -- */

/**
*  @brief
*    Create a value type from @data with size @bytes and typeid @id
*
*  @param[in] data
*    Pointer to memory block
*
*  @param[in] bytes
*    Size in bytes of the memory block @data
*
*  @param[in] id
*    Type of memory block @data
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_type_create(const void *data, size_t bytes, type_id id);

/**
*  @brief
*    Make a deep copy of value @v
*
*  @param[in] v
*    Reference to the value is going to be copied
*
*  @return
*    Pointer to a deep copy of new value if success, null otherwhise
*/
REFLECT_API struct value_type *value_type_copy(struct value_type *v);

/**
*  @brief
*    Compare two values, they are equal if they have the same type and:
*    arrays and maps have equal elements in the same order, scalars, strings
*    and buffers have the same content and the rest of types (pointers, futures,
*    functions, classes, objects, exceptions, throwables, types and templates)
*    point to the same instance
*
*  @param[in] left
*    Reference to the first value
*
*  @param[in] right
*    Reference to the second value
*
*  @return
*    Zero if the values are equal, different from zero otherwise
*/
REFLECT_API int value_type_equal(struct value_type *left, struct value_type *right);

/**
*  @brief
*    Creates a new pointer value, with a reference to the
*    data contained inside the value @v. For example:
*
*    value v = value_create_int(20);
*    value ptr = value_type_reference(v);
*
*    In this case, ptr is a value equivalent to int*,
*    and it points directly to the integer contained in value v.
*    Note that if we destroy the value @v, the reference will
*    point to already freed memory, causing use-after-free when used.
*
*  @param[in] v
*    Reference to the value to be referenced
*
*  @return
*    A new value of type pointer, pointing to the @v data
*/
REFLECT_API struct value_type *value_type_reference(struct value_type *v);

/**
*  @brief
*    If you pass a reference previously created (i.e a value of
*    type pointer, pointing to another value), it returns the
*    original value. It does not modify the memory of the values
*    neither allocates anything. If the value @v is pointing to
*    has been deleted, it will cause an use-after-free. For example:
*
*    value v = value_create_int(20);
*    value ptr = value_type_reference(v);
*    value w = value_type_dereference(ptr);
*    assert(v == w); // Both are the same value
*
*  @param[in] v
*    Reference to the value to be dereferenced
*
*  @return
*    The value containing the data which ptr is pointing to
*/
REFLECT_API struct value_type *value_type_dereference(struct value_type *v);

/**
*  @brief
*    Returns the size of the value type
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Size in bytes of the value type
*/
REFLECT_API size_t value_type_size(struct value_type *v);

/**
*  @brief
*    Returns the amount of values this value contains
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Number of values @v represents
*/
REFLECT_API size_t value_type_count(void *v);

/**
*  @brief
*    Provide type id of value
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Return type id assigned to value
*/
REFLECT_API type_id value_type_id(struct value_type *v);

/**
*  @brief
*    Create a value from boolean @b
*
*  @param[in] b
*    Boolean will be copied into value
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_bool(boolean b);

/**
*  @brief
*    Create a value from char @c
*
*  @param[in] c
*    Character will be copied into value
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_char(char c);

/**
*  @brief
*    Create a value from short @s
*
*  @param[in] s
*    Short will be copied into value
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_short(short s);

/**
*  @brief
*    Create a value from integer @i
*
*  @param[in] i
*    Integer will be copied into value
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_int(int i);

/**
*  @brief
*    Create a value from long @l
*
*  @param[in] l
*    Long integer will be copied into value
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_long(long l);

/**
*  @brief
*    Create a value from single precision floating point number @f
*
*  @param[in] f
*    Float will be copied into value
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_float(float f);

/**
*  @brief
*    Create a value from double precision floating point number @d
*
*  @param[in] d
*    Double will be copied into value
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_double(double d);

/**
*  @brief
*    Create a value from a C string @str
*
*  @param[in] str
*    Constant string will be copied into value (needs to be null terminated)
*
*  @param[in] length
*    Length of the constant string
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_string(const char *str, size_t length);

/**
*  @brief
*    Create a value buffer from array @buffer
*
*  @param[in] arr
*    Constant memory block will be copied into value buffer
*
*  @param[in] size
*    Size in bytes of data contained in the array
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_buffer(const void *buffer, size_t size);

/**
*  @brief
*    Create a value array from array of values @values
*
*  @param[in] values
*    Constant array of values will be copied into value array
*
*  @param[in] size
*    Number of elements contained in the array
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_array(struct value_type *const *values, size_t size);

/**
*  @brief
*    Create a value map from array of tuples @map
*
*  @param[in] tuples
*    Constant array of tuples will be copied into value map
*
*  @param[in] size
*    Number of elements contained in the map
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_map(struct value_type *const *tuples, size_t size);

/**
*  @brief
*    Create a value from pointer @ptr
*
*  @param[in] ptr
*    Pointer to constant data will be copied into value
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_ptr(const void *ptr);

/**
*  @brief
*    Create a value from future @f
*
*  @param[in] f
*    Pointer to future will be copied into value
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_future(struct future_type *f);

/**
*  @brief
*    Create a value from function @f
*
*  @param[in] f
*    Pointer to function will be copied into value
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_function(struct function_type *f);

/**
*  @brief
*    Create a value from function @f binding a closure @c to it
*
*  @param[in] f
*    Pointer to constant data will be copied into value
*
*  @param[in] c
*    Pointer to closure that will be binded into function @f
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_function_closure(struct function_type *f, void *c);

/**
*  @brief
*    Create a value of type null
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_null(void);

/**
*  @brief
*    Create a value from function @c
*
*  @param[in] c
*    Pointer to class will be copied into value
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_class(struct class_type *c);

/**
*  @brief
*    Create a value from object @o
*
*  @param[in] o
*    Pointer to object will be copied into value
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_object(struct object_type *o);

/**
*  @brief
*    Create a value from exception @ex
*
*  @param[in] ex
*    Pointer to exception will be copied into value
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_exception(struct exception_type *ex);

/**
*  @brief
*    Create a value from throwable @th
*
*  @param[in] th
*    Pointer to throwable will be copied into value
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_throwable(struct throwable_type *th);

/**
*  @brief
*    Create a value from type @t
*
*  @param[in] t
*    Pointer to type will be copied into value
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_type(struct type_type *t);

/**
*  @brief
*    Create a value from template @tpl
*
*  @param[in] tpl
*    Pointer to template will be copied into value
*
*  @return
*    Pointer to value if success, null otherwise
*/
REFLECT_API struct value_type *value_create_template(struct template_type *tpl);

/**
*  @brief
*    Convert value @v to boolean
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to boolean
*/
REFLECT_API boolean value_to_bool(struct value_type *v);

/**
*  @brief
*    Convert value @v to char
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to char
*/
REFLECT_API char value_to_char(struct value_type *v);

/**
*  @brief
*    Convert value @v to short
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to short
*/
REFLECT_API short value_to_short(struct value_type *v);

/**
*  @brief
*    Convert value @v to integer
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to integer
*/
REFLECT_API int value_to_int(struct value_type *v);

/**
*  @brief
*    Convert value @v to long integer
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to long integer
*/
REFLECT_API long value_to_long(struct value_type *v);

/**
*  @brief
*    Convert value @v to single precision floating point
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to float
*/
REFLECT_API float value_to_float(struct value_type *v);

/**
*  @brief
*    Convert value @v to double precision floating point
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to dobule
*/
REFLECT_API double value_to_double(struct value_type *v);

/**
*  @brief
*    Convert value @v to string
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to a C string (null terminated)
*/
REFLECT_API char *value_to_string(struct value_type *v);

/**
*  @brief
*    Convert value @v to buffer
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to memory block
*/
REFLECT_API void *value_to_buffer(struct value_type *v);

/**
*  @brief
*    Convert value @v to array of values
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to array of values
*/
REFLECT_API struct value_type **value_to_array(struct value_type *v);

/**
*  @brief
*    Convert value @v to map
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to map (array of tuples (array of values))
*/
REFLECT_API struct value_type **value_to_map(struct value_type *v);

/**
*  @brief
*    Convert value @v to pointer
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to pointer
*/
REFLECT_API void *value_to_ptr(struct value_type *v);

/**
*  @brief
*    Convert value @v to future
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to future
*/
REFLECT_API struct future_type *value_to_future(struct value_type *v);

/**
*  @brief
*    Convert value @v to function
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to function
*/
REFLECT_API struct function_type *value_to_function(struct value_type *v);

/**
*  @brief
*    Convert value @v to null
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to null
*/
REFLECT_API void *value_to_null(struct value_type *v);

/**
*  @brief
*    Convert value @v to class
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to class
*/
REFLECT_API struct class_type *value_to_class(struct value_type *v);

/**
*  @brief
*    Convert value @v to object
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to object
*/
REFLECT_API struct object_type *value_to_object(struct value_type *v);

/**
*  @brief
*    Convert value @v to exception
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to exception
*/
REFLECT_API struct exception_type *value_to_exception(struct value_type *v);

/**
*  @brief
*    Convert value @v to throwable
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to throwable
*/
REFLECT_API struct throwable_type *value_to_throwable(struct value_type *v);

/**
*  @brief
*    Convert value @v to type
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to type
*/
REFLECT_API struct type_type *value_to_type(struct value_type *v);

/**
*  @brief
*    Convert value @v to template
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value converted to template
*/
REFLECT_API struct template_type *value_to_template(struct value_type *v);

/**
*  @brief
*    Assign boolean @b to value @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] b
*    Boolean to be assigned to value @v
*
*  @return
*    Value with boolean @b assigned to it
*/
REFLECT_API struct value_type *value_from_bool(struct value_type *v, boolean b);

/**
*  @brief
*    Assign character @c to value @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] c
*    Character to be assigned to value @v
*
*  @return
*    Value with char @c assigned to it
*/
REFLECT_API struct value_type *value_from_char(struct value_type *v, char c);

/**
*  @brief
*    Assign short @s to value @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] s
*    Short to be assigned to value @v
*
*  @return
*    Value with short @s assigned to it
*/
REFLECT_API struct value_type *value_from_short(struct value_type *v, short s);

/**
*  @brief
*    Assign integer @i to value @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] i
*    Integer to be assigned to value @v
*
*  @return
*    Value with integer @i assigned to it
*/
REFLECT_API struct value_type *value_from_int(struct value_type *v, int i);

/**
*  @brief
*    Assign long integer @l to value @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] l
*    Long integer to be assigned to value @v
*
*  @return
*    Value with long @l assigned to it
*/
REFLECT_API struct value_type *value_from_long(struct value_type *v, long l);

/**
*  @brief
*    Assign single precision floating point @f to value @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] f
*    Float to be assigned to value @v
*
*  @return
*    Value with float @f assigned to it
*/
REFLECT_API struct value_type *value_from_float(struct value_type *v, float f);

/**
*  @brief
*    Assign double precision floating point @d to value @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] d
*    Double to be assigned to value @v
*
*  @return
*    Value with double @d assigned to it
*/
REFLECT_API struct value_type *value_from_double(struct value_type *v, double d);

/**
*  @brief
*    Assign string @str to value @v, truncates to @v size if it is smaller
*    than @length + 1. It does not add null terminator if truncated.
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] str
*    Constant string to be assigned to value @v (it needs to be null terminated)
*
*  @param[in] length
*    Length of the constant string @str
*
*  @return
*    Value with string @str assigned to it
*/
REFLECT_API struct value_type *value_from_string(struct value_type *v, const char *str, size_t length);

/**
*  @brief
*    Assign array @buffer to value @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] buffer
*    Constant byte array to be assigned to value @v
*
*  @param[in] size
*    Size in bytes of data contained in @buffer
*
*  @return
*    Value with array @buffer assigned to it
*/
REFLECT_API struct value_type *value_from_buffer(struct value_type *v, const void *buffer, size_t size);

/**
*  @brief
*    Assign array of values @values to value array @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] values
*    Constant array of values to be assigned to value array @v
*
*  @param[in] size
*    Number of values contained in constant array @values
*
*  @return
*    Value with array of values @values assigned to it
*/
REFLECT_API struct value_type *value_from_array(struct value_type *v, struct value_type *const *values, size_t size);

/**
*  @brief
*    Assign array of values @values to value map @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] tuples
*    Constant array of tuples to be assigned to value map @v
*
*  @param[in] size
*    Number of values contained in constant array @tuples
*
*  @return
*    Value with array of tuples @tuples assigned to it
*/
REFLECT_API struct value_type *value_from_map(struct value_type *v, struct value_type *const *tuples, size_t size);

/**
*  @brief
*    Assign pointer reference @ptr to value @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] ptr
*    Pointer to be assigned to value @v
*
*  @return
*    Value with pointer @ptr assigned to it
*/
REFLECT_API struct value_type *value_from_ptr(struct value_type *v, const void *ptr);

/**
*  @brief
*    Assign future reference @f to value @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] f
*    Future to be assigned to value @v
*
*  @return
*    Value with future @future assigned to it
*/
REFLECT_API struct value_type *value_from_future(struct value_type *v, struct future_type *f);

/**
*  @brief
*    Assign function reference @f to value @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] f
*    Function to be assigned to value @v
*
*  @return
*    Value with function @f assigned to it
*/
REFLECT_API struct value_type *value_from_function(struct value_type *v, struct function_type *f);

/**
*  @brief
*    Assign null to value @v
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Value with null assigned to it
*/
REFLECT_API struct value_type *value_from_null(struct value_type *v);

/**
*  @brief
*    Assign class reference @c to value @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] c
*    Class to be assigned to value @v
*
*  @return
*    Value with class @c assigned to it
*/
REFLECT_API struct value_type *value_from_class(struct value_type *v, struct class_type *c);

/**
*  @brief
*    Assign object reference @o to value @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] o
*    Object to be assigned to value @v
*
*  @return
*    Value with object @o assigned to it
*/
REFLECT_API struct value_type *value_from_object(struct value_type *v, struct object_type *o);

/**
*  @brief
*    Assign exception reference @ex to value @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] ex
*    Exception to be assigned to value @v
*
*  @return
*    Value with exception @ex assigned to it
*/
REFLECT_API struct value_type *value_from_exception(struct value_type *v, struct exception_type *ex);

/**
*  @brief
*    Assign throwable reference @ex to value @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] th
*    Throwable to be assigned to value @v
*
*  @return
*    Value with throwable @th assigned to it
*/
REFLECT_API struct value_type *value_from_throwable(struct value_type *v, struct throwable_type *th);

/**
*  @brief
*    Assign type reference @t to value @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] t
*    Type to be assigned to value @v
*
*  @return
*    Value with type @t assigned to it
*/
REFLECT_API struct value_type *value_from_type(struct value_type *v, struct type_type *t);

/**
*  @brief
*    Assign template reference @tpl to value @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] tpl
*    Template to be assigned to value @v
*
*  @return
*    Value with template @tpl assigned to it
*/
REFLECT_API struct value_type *value_from_template(struct value_type *v, struct template_type *tpl);

/**
*  @brief
*    Destroy recursively a value type @v
*
*  @param[in] v
*    Reference to the value
*
*/
REFLECT_API void value_type_destroy(struct value_type *v);

#ifdef __cplusplus
}
#endif

#endif /* REFLECT_VALUE_TYPE_H */
