/*
 *	MetaCall Go Port by Parra Studios
 *	A frontend for Go language bindings in MetaCall.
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

package metacall

/*
#include <metacall/metacall.h>

extern metacall_value_t *goResolve(metacall_value_t *, void *);
extern metacall_value_t *goReject(metacall_value_t *, void *);

metacall_value_t *resolveCgo(metacall_value_t *v, void *ctx) {
	return goResolve(v, ctx);
}

metacall_value_t *rejectCgo(metacall_value_t *v, void *ctx) {
	return goReject(v, ctx);
}
*/
import "C"
