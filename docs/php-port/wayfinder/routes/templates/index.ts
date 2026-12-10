import { queryParams, type RouteQueryOptions, type RouteDefinition, type RouteFormDefinition, applyUrlDefaults } from './../../wayfinder'
/**
* @see \App\Http\Controllers\Templates\TemplateController::index
* @see app/Http/Controllers/Templates/TemplateController.php:27
* @route '/{current_team}/templates'
*/
export const index = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: index.url(args, options),
    method: 'get',
})

index.definition = {
    methods: ["get","head"],
    url: '/{current_team}/templates',
} satisfies RouteDefinition<["get","head"]>

/**
* @see \App\Http\Controllers\Templates\TemplateController::index
* @see app/Http/Controllers/Templates/TemplateController.php:27
* @route '/{current_team}/templates'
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
* @see \App\Http\Controllers\Templates\TemplateController::index
* @see app/Http/Controllers/Templates/TemplateController.php:27
* @route '/{current_team}/templates'
*/
index.get = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: index.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Templates\TemplateController::index
* @see app/Http/Controllers/Templates/TemplateController.php:27
* @route '/{current_team}/templates'
*/
index.head = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'head'> => ({
    url: index.url(args, options),
    method: 'head',
})

/**
* @see \App\Http\Controllers\Templates\TemplateController::index
* @see app/Http/Controllers/Templates/TemplateController.php:27
* @route '/{current_team}/templates'
*/
const indexForm = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: index.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Templates\TemplateController::index
* @see app/Http/Controllers/Templates/TemplateController.php:27
* @route '/{current_team}/templates'
*/
indexForm.get = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: index.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Templates\TemplateController::index
* @see app/Http/Controllers/Templates/TemplateController.php:27
* @route '/{current_team}/templates'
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
* @see \App\Http\Controllers\Templates\TemplateController::store
* @see app/Http/Controllers/Templates/TemplateController.php:69
* @route '/{current_team}/templates'
*/
export const store = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

store.definition = {
    methods: ["post"],
    url: '/{current_team}/templates',
} satisfies RouteDefinition<["post"]>

/**
* @see \App\Http\Controllers\Templates\TemplateController::store
* @see app/Http/Controllers/Templates/TemplateController.php:69
* @route '/{current_team}/templates'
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
* @see \App\Http\Controllers\Templates\TemplateController::store
* @see app/Http/Controllers/Templates/TemplateController.php:69
* @route '/{current_team}/templates'
*/
store.post = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Templates\TemplateController::store
* @see app/Http/Controllers/Templates/TemplateController.php:69
* @route '/{current_team}/templates'
*/
const storeForm = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Templates\TemplateController::store
* @see app/Http/Controllers/Templates/TemplateController.php:69
* @route '/{current_team}/templates'
*/
storeForm.post = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

store.form = storeForm

/**
* @see \App\Http\Controllers\Templates\TemplateController::show
* @see app/Http/Controllers/Templates/TemplateController.php:86
* @route '/{current_team}/templates/{template}'
*/
export const show = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: show.url(args, options),
    method: 'get',
})

show.definition = {
    methods: ["get","head"],
    url: '/{current_team}/templates/{template}',
} satisfies RouteDefinition<["get","head"]>

/**
* @see \App\Http\Controllers\Templates\TemplateController::show
* @see app/Http/Controllers/Templates/TemplateController.php:86
* @route '/{current_team}/templates/{template}'
*/
show.url = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions) => {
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

    return show.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{template}', parsedArgs.template.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Templates\TemplateController::show
* @see app/Http/Controllers/Templates/TemplateController.php:86
* @route '/{current_team}/templates/{template}'
*/
show.get = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: show.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Templates\TemplateController::show
* @see app/Http/Controllers/Templates/TemplateController.php:86
* @route '/{current_team}/templates/{template}'
*/
show.head = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'head'> => ({
    url: show.url(args, options),
    method: 'head',
})

/**
* @see \App\Http\Controllers\Templates\TemplateController::show
* @see app/Http/Controllers/Templates/TemplateController.php:86
* @route '/{current_team}/templates/{template}'
*/
const showForm = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: show.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Templates\TemplateController::show
* @see app/Http/Controllers/Templates/TemplateController.php:86
* @route '/{current_team}/templates/{template}'
*/
showForm.get = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: show.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Templates\TemplateController::show
* @see app/Http/Controllers/Templates/TemplateController.php:86
* @route '/{current_team}/templates/{template}'
*/
showForm.head = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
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
* @see \App\Http\Controllers\Templates\TemplateController::update
* @see app/Http/Controllers/Templates/TemplateController.php:134
* @route '/{current_team}/templates/{template}'
*/
export const update = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: update.url(args, options),
    method: 'patch',
})

update.definition = {
    methods: ["patch"],
    url: '/{current_team}/templates/{template}',
} satisfies RouteDefinition<["patch"]>

/**
* @see \App\Http\Controllers\Templates\TemplateController::update
* @see app/Http/Controllers/Templates/TemplateController.php:134
* @route '/{current_team}/templates/{template}'
*/
update.url = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions) => {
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

    return update.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{template}', parsedArgs.template.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Templates\TemplateController::update
* @see app/Http/Controllers/Templates/TemplateController.php:134
* @route '/{current_team}/templates/{template}'
*/
update.patch = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: update.url(args, options),
    method: 'patch',
})

/**
* @see \App\Http\Controllers\Templates\TemplateController::update
* @see app/Http/Controllers/Templates/TemplateController.php:134
* @route '/{current_team}/templates/{template}'
*/
const updateForm = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: update.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'PATCH',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Templates\TemplateController::update
* @see app/Http/Controllers/Templates/TemplateController.php:134
* @route '/{current_team}/templates/{template}'
*/
updateForm.patch = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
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
* @see \App\Http\Controllers\Templates\TemplateController::destroy
* @see app/Http/Controllers/Templates/TemplateController.php:153
* @route '/{current_team}/templates/{template}'
*/
export const destroy = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

destroy.definition = {
    methods: ["delete"],
    url: '/{current_team}/templates/{template}',
} satisfies RouteDefinition<["delete"]>

/**
* @see \App\Http\Controllers\Templates\TemplateController::destroy
* @see app/Http/Controllers/Templates/TemplateController.php:153
* @route '/{current_team}/templates/{template}'
*/
destroy.url = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions) => {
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

    return destroy.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{template}', parsedArgs.template.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Templates\TemplateController::destroy
* @see app/Http/Controllers/Templates/TemplateController.php:153
* @route '/{current_team}/templates/{template}'
*/
destroy.delete = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

/**
* @see \App\Http\Controllers\Templates\TemplateController::destroy
* @see app/Http/Controllers/Templates/TemplateController.php:153
* @route '/{current_team}/templates/{template}'
*/
const destroyForm = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: destroy.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Templates\TemplateController::destroy
* @see app/Http/Controllers/Templates/TemplateController.php:153
* @route '/{current_team}/templates/{template}'
*/
destroyForm.delete = (args: { current_team: string | { slug: string }, template: number | { id: number } } | [current_team: string | { slug: string }, template: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: destroy.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

destroy.form = destroyForm

const templates = {
    index: Object.assign(index, index),
    store: Object.assign(store, store),
    show: Object.assign(show, show),
    update: Object.assign(update, update),
    destroy: Object.assign(destroy, destroy),
}

export default templates