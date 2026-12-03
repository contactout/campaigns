import { queryParams, type RouteQueryOptions, type RouteDefinition, type RouteFormDefinition, applyUrlDefaults } from './../../wayfinder'
/**
* @see \App\Http\Controllers\Templates\SignatureController::index
* @see app/Http/Controllers/Templates/SignatureController.php:24
* @route '/{current_team}/signatures'
*/
export const index = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: index.url(args, options),
    method: 'get',
})

index.definition = {
    methods: ["get","head"],
    url: '/{current_team}/signatures',
} satisfies RouteDefinition<["get","head"]>

/**
* @see \App\Http\Controllers\Templates\SignatureController::index
* @see app/Http/Controllers/Templates/SignatureController.php:24
* @route '/{current_team}/signatures'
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
* @see \App\Http\Controllers\Templates\SignatureController::index
* @see app/Http/Controllers/Templates/SignatureController.php:24
* @route '/{current_team}/signatures'
*/
index.get = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: index.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Templates\SignatureController::index
* @see app/Http/Controllers/Templates/SignatureController.php:24
* @route '/{current_team}/signatures'
*/
index.head = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'head'> => ({
    url: index.url(args, options),
    method: 'head',
})

/**
* @see \App\Http\Controllers\Templates\SignatureController::index
* @see app/Http/Controllers/Templates/SignatureController.php:24
* @route '/{current_team}/signatures'
*/
const indexForm = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: index.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Templates\SignatureController::index
* @see app/Http/Controllers/Templates/SignatureController.php:24
* @route '/{current_team}/signatures'
*/
indexForm.get = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: index.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Templates\SignatureController::index
* @see app/Http/Controllers/Templates/SignatureController.php:24
* @route '/{current_team}/signatures'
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
* @see \App\Http\Controllers\Templates\SignatureController::store
* @see app/Http/Controllers/Templates/SignatureController.php:53
* @route '/{current_team}/signatures'
*/
export const store = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

store.definition = {
    methods: ["post"],
    url: '/{current_team}/signatures',
} satisfies RouteDefinition<["post"]>

/**
* @see \App\Http\Controllers\Templates\SignatureController::store
* @see app/Http/Controllers/Templates/SignatureController.php:53
* @route '/{current_team}/signatures'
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
* @see \App\Http\Controllers\Templates\SignatureController::store
* @see app/Http/Controllers/Templates/SignatureController.php:53
* @route '/{current_team}/signatures'
*/
store.post = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Templates\SignatureController::store
* @see app/Http/Controllers/Templates/SignatureController.php:53
* @route '/{current_team}/signatures'
*/
const storeForm = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Templates\SignatureController::store
* @see app/Http/Controllers/Templates/SignatureController.php:53
* @route '/{current_team}/signatures'
*/
storeForm.post = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

store.form = storeForm

/**
* @see \App\Http\Controllers\Templates\SignatureController::update
* @see app/Http/Controllers/Templates/SignatureController.php:70
* @route '/{current_team}/signatures/{signature}'
*/
export const update = (args: { current_team: string | { slug: string }, signature: number | { id: number } } | [current_team: string | { slug: string }, signature: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: update.url(args, options),
    method: 'patch',
})

update.definition = {
    methods: ["patch"],
    url: '/{current_team}/signatures/{signature}',
} satisfies RouteDefinition<["patch"]>

/**
* @see \App\Http\Controllers\Templates\SignatureController::update
* @see app/Http/Controllers/Templates/SignatureController.php:70
* @route '/{current_team}/signatures/{signature}'
*/
update.url = (args: { current_team: string | { slug: string }, signature: number | { id: number } } | [current_team: string | { slug: string }, signature: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            signature: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        signature: typeof args.signature === 'object'
        ? args.signature.id
        : args.signature,
    }

    return update.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{signature}', parsedArgs.signature.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Templates\SignatureController::update
* @see app/Http/Controllers/Templates/SignatureController.php:70
* @route '/{current_team}/signatures/{signature}'
*/
update.patch = (args: { current_team: string | { slug: string }, signature: number | { id: number } } | [current_team: string | { slug: string }, signature: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: update.url(args, options),
    method: 'patch',
})

/**
* @see \App\Http\Controllers\Templates\SignatureController::update
* @see app/Http/Controllers/Templates/SignatureController.php:70
* @route '/{current_team}/signatures/{signature}'
*/
const updateForm = (args: { current_team: string | { slug: string }, signature: number | { id: number } } | [current_team: string | { slug: string }, signature: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: update.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'PATCH',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Templates\SignatureController::update
* @see app/Http/Controllers/Templates/SignatureController.php:70
* @route '/{current_team}/signatures/{signature}'
*/
updateForm.patch = (args: { current_team: string | { slug: string }, signature: number | { id: number } } | [current_team: string | { slug: string }, signature: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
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
* @see \App\Http\Controllers\Templates\SignatureController::destroy
* @see app/Http/Controllers/Templates/SignatureController.php:89
* @route '/{current_team}/signatures/{signature}'
*/
export const destroy = (args: { current_team: string | { slug: string }, signature: number | { id: number } } | [current_team: string | { slug: string }, signature: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

destroy.definition = {
    methods: ["delete"],
    url: '/{current_team}/signatures/{signature}',
} satisfies RouteDefinition<["delete"]>

/**
* @see \App\Http\Controllers\Templates\SignatureController::destroy
* @see app/Http/Controllers/Templates/SignatureController.php:89
* @route '/{current_team}/signatures/{signature}'
*/
destroy.url = (args: { current_team: string | { slug: string }, signature: number | { id: number } } | [current_team: string | { slug: string }, signature: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            signature: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        signature: typeof args.signature === 'object'
        ? args.signature.id
        : args.signature,
    }

    return destroy.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{signature}', parsedArgs.signature.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Templates\SignatureController::destroy
* @see app/Http/Controllers/Templates/SignatureController.php:89
* @route '/{current_team}/signatures/{signature}'
*/
destroy.delete = (args: { current_team: string | { slug: string }, signature: number | { id: number } } | [current_team: string | { slug: string }, signature: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

/**
* @see \App\Http\Controllers\Templates\SignatureController::destroy
* @see app/Http/Controllers/Templates/SignatureController.php:89
* @route '/{current_team}/signatures/{signature}'
*/
const destroyForm = (args: { current_team: string | { slug: string }, signature: number | { id: number } } | [current_team: string | { slug: string }, signature: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: destroy.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Templates\SignatureController::destroy
* @see app/Http/Controllers/Templates/SignatureController.php:89
* @route '/{current_team}/signatures/{signature}'
*/
destroyForm.delete = (args: { current_team: string | { slug: string }, signature: number | { id: number } } | [current_team: string | { slug: string }, signature: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: destroy.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

destroy.form = destroyForm

const signatures = {
    index: Object.assign(index, index),
    store: Object.assign(store, store),
    update: Object.assign(update, update),
    destroy: Object.assign(destroy, destroy),
}

export default signatures