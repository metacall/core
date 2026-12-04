/*
 *	Configuration Library by Parra Studios
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A cross-platform library for managing multiple configuration formats.
 *
 */

#ifndef CONFIGURATION_SINGLETON_H
#define CONFIGURATION_SINGLETON_H

/* -- Headers -- */

#include <configuration/configuration_api.h>

#include <configuration/configuration_object.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Forward Declarations -- */

struct configuration_singleton_type;

/* -- Methods -- */

/**
*  @brief
*    Wrapper of configuration singleton instance
*
*  @return
*    Pointer to configuration singleton instance
*
*/
CONFIGURATION_API struct configuration_singleton_type *configuration_singleton_instance(void);

/**
*  @brief
*    Initialize configuration singleton
*
*  @param[in] global
*    Reference to global configuration object
*
*  @return
*    Returns zero on correct configuration singleton initialization, distinct from zero otherwise
*
*/
CONFIGURATION_API int configuration_singleton_initialize(struct configuration_type *global);

/**
*  @brief
*    Register configuration object into scope map
*
*  @param[in] config
*    Pointer to configuration object
*
*  @return
*    Returns zero on correct configuration singleton insertion, distinct from zero otherwise
*
*/
CONFIGURATION_API int configuration_singleton_register(struct configuration_type *config);

/**
*  @brief
*    Retrieve configuration object from scope map by @name
*
*  @param[in] name
*    Index which references the configuration object to be retrieved
*
*  @return
*    Returns pointer to configuration object if exists, null otherwise
*
*/
CONFIGURATION_API struct configuration_type *configuration_singleton_get(const char *name);

/**
*  @brief
*    Remove configuration object from scope map
*
*  @param[in] config
*    Pointer to configuration object
*
*  @return
*    Returns zero on correct configuration singleton removing, distinct from zero otherwise
*
*/
CONFIGURATION_API int configuration_singleton_clear(struct configuration_type *config);

/**
*  @brief
*    Destroy configuration singleton
*
*/
CONFIGURATION_API void configuration_singleton_destroy(void);

#ifdef __cplusplus
}
#endif

#endif /* CONFIGURATION_SINGLETON_H */
