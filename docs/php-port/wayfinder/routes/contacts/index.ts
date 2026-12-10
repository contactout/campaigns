import { queryParams, type RouteQueryOptions, type RouteDefinition, type RouteFormDefinition, applyUrlDefaults } from './../../wayfinder'
import imports from './imports'
/**
* @see \App\Http\Controllers\Contacts\ContactController::index
* @see app/Http/Controllers/Contacts/ContactController.php:41
* @route '/{current_team}/contacts'
*/
export const index = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: index.url(args, options),
    method: 'get',
})

index.definition = {
    methods: ["get","head"],
    url: '/{current_team}/contacts',
} satisfies RouteDefinition<["get","head"]>

/**
* @see \App\Http\Controllers\Contacts\ContactController::index
* @see app/Http/Controllers/Contacts/ContactController.php:41
* @route '/{current_team}/contacts'
*/
index.url = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions) => {
    if (typeof args === 'string' || typeof args === 'number') {
        args = { current_team: args }
    }

    if (typeof args === 'object' && !Array.isArray(args) && 'slug' in args) {
        args = { current_team: args.slug }
    }

    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
    }

    return index.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Contacts\ContactController::index
* @see app/Http/Controllers/Contacts/ContactController.php:41
* @route '/{current_team}/contacts'
*/
index.get = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: index.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Contacts\ContactController::index
* @see app/Http/Controllers/Contacts/ContactController.php:41
* @route '/{current_team}/contacts'
*/
index.head = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'head'> => ({
    url: index.url(args, options),
    method: 'head',
})

/**
* @see \App\Http\Controllers\Contacts\ContactController::index
* @see app/Http/Controllers/Contacts/ContactController.php:41
* @route '/{current_team}/contacts'
*/
const indexForm = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: index.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Contacts\ContactController::index
* @see app/Http/Controllers/Contacts/ContactController.php:41
* @route '/{current_team}/contacts'
*/
indexForm.get = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: index.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Contacts\ContactController::index
* @see app/Http/Controllers/Contacts/ContactController.php:41
* @route '/{current_team}/contacts'
*/
indexForm.head = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: index.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'HEAD',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'get',
})

index.form = indexForm

/**
* @see \App\Http\Controllers\Contacts\ContactController::store
* @see app/Http/Controllers/Contacts/ContactController.php:105
* @route '/{current_team}/contacts'
*/
export const store = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

store.definition = {
    methods: ["post"],
    url: '/{current_team}/contacts',
} satisfies RouteDefinition<["post"]>

/**
* @see \App\Http\Controllers\Contacts\ContactController::store
* @see app/Http/Controllers/Contacts/ContactController.php:105
* @route '/{current_team}/contacts'
*/
store.url = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions) => {
    if (typeof args === 'string' || typeof args === 'number') {
        args = { current_team: args }
    }

    if (typeof args === 'object' && !Array.isArray(args) && 'slug' in args) {
        args = { current_team: args.slug }
    }

    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
    }

    return store.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Contacts\ContactController::store
* @see app/Http/Controllers/Contacts/ContactController.php:105
* @route '/{current_team}/contacts'
*/
store.post = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Contacts\ContactController::store
* @see app/Http/Controllers/Contacts/ContactController.php:105
* @route '/{current_team}/contacts'
*/
const storeForm = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Contacts\ContactController::store
* @see app/Http/Controllers/Contacts/ContactController.php:105
* @route '/{current_team}/contacts'
*/
storeForm.post = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

store.form = storeForm

/**
* @see \App\Http\Controllers\Contacts\ContactController::show
* @see app/Http/Controllers/Contacts/ContactController.php:122
* @route '/{current_team}/contacts/{contact}'
*/
export const show = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: show.url(args, options),
    method: 'get',
})

show.definition = {
    methods: ["get","head"],
    url: '/{current_team}/contacts/{contact}',
} satisfies RouteDefinition<["get","head"]>

/**
* @see \App\Http\Controllers\Contacts\ContactController::show
* @see app/Http/Controllers/Contacts/ContactController.php:122
* @route '/{current_team}/contacts/{contact}'
*/
show.url = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            contact: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        contact: typeof args.contact === 'object'
        ? args.contact.id
        : args.contact,
    }

    return show.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{contact}', parsedArgs.contact.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Contacts\ContactController::show
* @see app/Http/Controllers/Contacts/ContactController.php:122
* @route '/{current_team}/contacts/{contact}'
*/
show.get = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: show.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Contacts\ContactController::show
* @see app/Http/Controllers/Contacts/ContactController.php:122
* @route '/{current_team}/contacts/{contact}'
*/
show.head = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'head'> => ({
    url: show.url(args, options),
    method: 'head',
})

/**
* @see \App\Http\Controllers\Contacts\ContactController::show
* @see app/Http/Controllers/Contacts/ContactController.php:122
* @route '/{current_team}/contacts/{contact}'
*/
const showForm = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: show.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Contacts\ContactController::show
* @see app/Http/Controllers/Contacts/ContactController.php:122
* @route '/{current_team}/contacts/{contact}'
*/
showForm.get = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: show.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Contacts\ContactController::show
* @see app/Http/Controllers/Contacts/ContactController.php:122
* @route '/{current_team}/contacts/{contact}'
*/
showForm.head = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: show.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'HEAD',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'get',
})

show.form = showForm

/**
* @see \App\Http\Controllers\Contacts\ContactController::update
* @see app/Http/Controllers/Contacts/ContactController.php:193
* @route '/{current_team}/contacts/{contact}'
*/
export const update = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: update.url(args, options),
    method: 'patch',
})

update.definition = {
    methods: ["patch"],
    url: '/{current_team}/contacts/{contact}',
} satisfies RouteDefinition<["patch"]>

/**
* @see \App\Http\Controllers\Contacts\ContactController::update
* @see app/Http/Controllers/Contacts/ContactController.php:193
* @route '/{current_team}/contacts/{contact}'
*/
update.url = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            contact: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        contact: typeof args.contact === 'object'
        ? args.contact.id
        : args.contact,
    }

    return update.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{contact}', parsedArgs.contact.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Contacts\ContactController::update
* @see app/Http/Controllers/Contacts/ContactController.php:193
* @route '/{current_team}/contacts/{contact}'
*/
update.patch = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: update.url(args, options),
    method: 'patch',
})

/**
* @see \App\Http\Controllers\Contacts\ContactController::update
* @see app/Http/Controllers/Contacts/ContactController.php:193
* @route '/{current_team}/contacts/{contact}'
*/
const updateForm = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: update.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'PATCH',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Contacts\ContactController::update
* @see app/Http/Controllers/Contacts/ContactController.php:193
* @route '/{current_team}/contacts/{contact}'
*/
updateForm.patch = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: update.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'PATCH',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

update.form = updateForm

/**
* @see \App\Http\Controllers\Contacts\ContactController::cell
* @see app/Http/Controllers/Contacts/ContactController.php:212
* @route '/{current_team}/contacts/{contact}/cell'
*/
export const cell = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: cell.url(args, options),
    method: 'patch',
})

cell.definition = {
    methods: ["patch"],
    url: '/{current_team}/contacts/{contact}/cell',
} satisfies RouteDefinition<["patch"]>

/**
* @see \App\Http\Controllers\Contacts\ContactController::cell
* @see app/Http/Controllers/Contacts/ContactController.php:212
* @route '/{current_team}/contacts/{contact}/cell'
*/
cell.url = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            contact: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        contact: typeof args.contact === 'object'
        ? args.contact.id
        : args.contact,
    }

    return cell.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{contact}', parsedArgs.contact.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Contacts\ContactController::cell
* @see app/Http/Controllers/Contacts/ContactController.php:212
* @route '/{current_team}/contacts/{contact}/cell'
*/
cell.patch = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: cell.url(args, options),
    method: 'patch',
})

/**
* @see \App\Http\Controllers\Contacts\ContactController::cell
* @see app/Http/Controllers/Contacts/ContactController.php:212
* @route '/{current_team}/contacts/{contact}/cell'
*/
const cellForm = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: cell.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'PATCH',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Contacts\ContactController::cell
* @see app/Http/Controllers/Contacts/ContactController.php:212
* @route '/{current_team}/contacts/{contact}/cell'
*/
cellForm.patch = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: cell.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'PATCH',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

cell.form = cellForm

/**
* @see \App\Http\Controllers\Contacts\ContactController::property
* @see app/Http/Controllers/Contacts/ContactController.php:232
* @route '/{current_team}/contacts/{contact}/property'
*/
export const property = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: property.url(args, options),
    method: 'patch',
})

property.definition = {
    methods: ["patch"],
    url: '/{current_team}/contacts/{contact}/property',
} satisfies RouteDefinition<["patch"]>

/**
* @see \App\Http\Controllers\Contacts\ContactController::property
* @see app/Http/Controllers/Contacts/ContactController.php:232
* @route '/{current_team}/contacts/{contact}/property'
*/
property.url = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            contact: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        contact: typeof args.contact === 'object'
        ? args.contact.id
        : args.contact,
    }

    return property.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{contact}', parsedArgs.contact.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Contacts\ContactController::property
* @see app/Http/Controllers/Contacts/ContactController.php:232
* @route '/{current_team}/contacts/{contact}/property'
*/
property.patch = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: property.url(args, options),
    method: 'patch',
})

/**
* @see \App\Http\Controllers\Contacts\ContactController::property
* @see app/Http/Controllers/Contacts/ContactController.php:232
* @route '/{current_team}/contacts/{contact}/property'
*/
const propertyForm = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: property.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'PATCH',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Contacts\ContactController::property
* @see app/Http/Controllers/Contacts/ContactController.php:232
* @route '/{current_team}/contacts/{contact}/property'
*/
propertyForm.patch = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: property.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'PATCH',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

property.form = propertyForm

/**
* @see \App\Http\Controllers\Contacts\ContactController::destroy
* @see app/Http/Controllers/Contacts/ContactController.php:252
* @route '/{current_team}/contacts/{contact}'
*/
export const destroy = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

destroy.definition = {
    methods: ["delete"],
    url: '/{current_team}/contacts/{contact}',
} satisfies RouteDefinition<["delete"]>

/**
* @see \App\Http\Controllers\Contacts\ContactController::destroy
* @see app/Http/Controllers/Contacts/ContactController.php:252
* @route '/{current_team}/contacts/{contact}'
*/
destroy.url = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            contact: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        contact: typeof args.contact === 'object'
        ? args.contact.id
        : args.contact,
    }

    return destroy.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{contact}', parsedArgs.contact.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Contacts\ContactController::destroy
* @see app/Http/Controllers/Contacts/ContactController.php:252
* @route '/{current_team}/contacts/{contact}'
*/
destroy.delete = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

/**
* @see \App\Http\Controllers\Contacts\ContactController::destroy
* @see app/Http/Controllers/Contacts/ContactController.php:252
* @route '/{current_team}/contacts/{contact}'
*/
const destroyForm = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: destroy.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Contacts\ContactController::destroy
* @see app/Http/Controllers/Contacts/ContactController.php:252
* @route '/{current_team}/contacts/{contact}'
*/
destroyForm.delete = (args: { current_team: string | { slug: string }, contact: number | { id: number } } | [current_team: string | { slug: string }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: destroy.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

destroy.form = destroyForm

const contacts = {
    index: Object.assign(index, index),
    store: Object.assign(store, store),
    imports: Object.assign(imports, imports),
    show: Object.assign(show, show),
    update: Object.assign(update, update),
    cell: Object.assign(cell, cell),
    property: Object.assign(property, property),
    destroy: Object.assign(destroy, destroy),
}

export default contacts