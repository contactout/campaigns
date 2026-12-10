import { queryParams, type RouteQueryOptions, type RouteDefinition, type RouteFormDefinition, applyUrlDefaults } from './../../wayfinder'
/**
* @see \App\Http\Controllers\Templates\PlaceholderController::store
* @see app/Http/Controllers/Templates/PlaceholderController.php:23
* @route '/{current_team}/templates/{template}/placeholders'
*/
export const store = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

store.definition = {
    methods: ["post"],
    url: '/{current_team}/templates/{template}/placeholders',
} satisfies RouteDefinition<["post"]>

/**
* @see \App\Http\Controllers\Templates\PlaceholderController::store
* @see app/Http/Controllers/Templates/PlaceholderController.php:23
* @route '/{current_team}/templates/{template}/placeholders'
*/
store.url = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            template: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        template: typeof args.template === 'object'
        ? args.template.id
        : args.template,
    }

    return store.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{template}', parsedArgs.template.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Templates\PlaceholderController::store
* @see app/Http/Controllers/Templates/PlaceholderController.php:23
* @route '/{current_team}/templates/{template}/placeholders'
*/
store.post = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Templates\PlaceholderController::store
* @see app/Http/Controllers/Templates/PlaceholderController.php:23
* @route '/{current_team}/templates/{template}/placeholders'
*/
const storeForm = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Templates\PlaceholderController::store
* @see app/Http/Controllers/Templates/PlaceholderController.php:23
* @route '/{current_team}/templates/{template}/placeholders'
*/
storeForm.post = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

store.form = storeForm

/**
* @see \App\Http\Controllers\Templates\PlaceholderController::update
* @see app/Http/Controllers/Templates/PlaceholderController.php:42
* @route '/{current_team}/placeholders/{placeholder}'
*/
export const update = (args: { current_team: string | { slug: string }, placeholder: number | { id: number } } | [current_team: string | { slug: string }, placeholder: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: update.url(args, options),
    method: 'patch',
})

update.definition = {
    methods: ["patch"],
    url: '/{current_team}/placeholders/{placeholder}',
} satisfies RouteDefinition<["patch"]>

/**
* @see \App\Http\Controllers\Templates\PlaceholderController::update
* @see app/Http/Controllers/Templates/PlaceholderController.php:42
* @route '/{current_team}/placeholders/{placeholder}'
*/
update.url = (args: { current_team: string | { slug: string }, placeholder: number | { id: number } } | [current_team: string | { slug: string }, placeholder: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            placeholder: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        placeholder: typeof args.placeholder === 'object'
        ? args.placeholder.id
        : args.placeholder,
    }

    return update.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{placeholder}', parsedArgs.placeholder.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Templates\PlaceholderController::update
* @see app/Http/Controllers/Templates/PlaceholderController.php:42
* @route '/{current_team}/placeholders/{placeholder}'
*/
update.patch = (args: { current_team: string | { slug: string }, placeholder: number | { id: number } } | [current_team: string | { slug: string }, placeholder: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: update.url(args, options),
    method: 'patch',
})

/**
* @see \App\Http\Controllers\Templates\PlaceholderController::update
* @see app/Http/Controllers/Templates/PlaceholderController.php:42
* @route '/{current_team}/placeholders/{placeholder}'
*/
const updateForm = (args: { current_team: string | { slug: string }, placeholder: number | { id: number } } | [current_team: string | { slug: string }, placeholder: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: update.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'PATCH',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Templates\PlaceholderController::update
* @see app/Http/Controllers/Templates/PlaceholderController.php:42
* @route '/{current_team}/placeholders/{placeholder}'
*/
updateForm.patch = (args: { current_team: string | { slug: string }, placeholder: number | { id: number } } | [current_team: string | { slug: string }, placeholder: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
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
* @see \App\Http\Controllers\Templates\PlaceholderController::destroy
* @see app/Http/Controllers/Templates/PlaceholderController.php:61
* @route '/{current_team}/placeholders/{placeholder}'
*/
export const destroy = (args: { current_team: string | { slug: string }, placeholder: number | { id: number } } | [current_team: string | { slug: string }, placeholder: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

destroy.definition = {
    methods: ["delete"],
    url: '/{current_team}/placeholders/{placeholder}',
} satisfies RouteDefinition<["delete"]>

/**
* @see \App\Http\Controllers\Templates\PlaceholderController::destroy
* @see app/Http/Controllers/Templates/PlaceholderController.php:61
* @route '/{current_team}/placeholders/{placeholder}'
*/
destroy.url = (args: { current_team: string | { slug: string }, placeholder: number | { id: number } } | [current_team: string | { slug: string }, placeholder: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            placeholder: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        placeholder: typeof args.placeholder === 'object'
        ? args.placeholder.id
        : args.placeholder,
    }

    return destroy.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{placeholder}', parsedArgs.placeholder.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Templates\PlaceholderController::destroy
* @see app/Http/Controllers/Templates/PlaceholderController.php:61
* @route '/{current_team}/placeholders/{placeholder}'
*/
destroy.delete = (args: { current_team: string | { slug: string }, placeholder: number | { id: number } } | [current_team: string | { slug: string }, placeholder: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

/**
* @see \App\Http\Controllers\Templates\PlaceholderController::destroy
* @see app/Http/Controllers/Templates/PlaceholderController.php:61
* @route '/{current_team}/placeholders/{placeholder}'
*/
const destroyForm = (args: { current_team: string | { slug: string }, placeholder: number | { id: number } } | [current_team: string | { slug: string }, placeholder: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: destroy.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Templates\PlaceholderController::destroy
* @see app/Http/Controllers/Templates/PlaceholderController.php:61
* @route '/{current_team}/placeholders/{placeholder}'
*/
destroyForm.delete = (args: { current_team: string | { slug: string }, placeholder: number | { id: number } } | [current_team: string | { slug: string }, placeholder: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: destroy.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

destroy.form = destroyForm

const placeholders = {
    store: Object.assign(store, store),
    update: Object.assign(update, update),
    destroy: Object.assign(destroy, destroy),
}

export default placeholders