import { queryParams, type RouteQueryOptions, type RouteDefinition, type RouteFormDefinition, applyUrlDefaults } from './../../wayfinder'
/**
* @see \App\Http\Controllers\Contacts\ContactFieldController::store
* @see app/Http/Controllers/Contacts/ContactFieldController.php:22
* @route '/{current_team}/contact-fields'
*/
export const store = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

store.definition = {
    methods: ["post"],
    url: '/{current_team}/contact-fields',
} satisfies RouteDefinition<["post"]>

/**
* @see \App\Http\Controllers\Contacts\ContactFieldController::store
* @see app/Http/Controllers/Contacts/ContactFieldController.php:22
* @route '/{current_team}/contact-fields'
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
* @see \App\Http\Controllers\Contacts\ContactFieldController::store
* @see app/Http/Controllers/Contacts/ContactFieldController.php:22
* @route '/{current_team}/contact-fields'
*/
store.post = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Contacts\ContactFieldController::store
* @see app/Http/Controllers/Contacts/ContactFieldController.php:22
* @route '/{current_team}/contact-fields'
*/
const storeForm = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Contacts\ContactFieldController::store
* @see app/Http/Controllers/Contacts/ContactFieldController.php:22
* @route '/{current_team}/contact-fields'
*/
storeForm.post = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

store.form = storeForm

/**
* @see \App\Http\Controllers\Contacts\ContactFieldController::update
* @see app/Http/Controllers/Contacts/ContactFieldController.php:39
* @route '/{current_team}/contact-fields/{field}'
*/
export const update = (args: { current_team: string | { slug: string }, field: number | { id: number } } | [current_team: string | { slug: string }, field: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: update.url(args, options),
    method: 'patch',
})

update.definition = {
    methods: ["patch"],
    url: '/{current_team}/contact-fields/{field}',
} satisfies RouteDefinition<["patch"]>

/**
* @see \App\Http\Controllers\Contacts\ContactFieldController::update
* @see app/Http/Controllers/Contacts/ContactFieldController.php:39
* @route '/{current_team}/contact-fields/{field}'
*/
update.url = (args: { current_team: string | { slug: string }, field: number | { id: number } } | [current_team: string | { slug: string }, field: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            field: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        field: typeof args.field === 'object'
        ? args.field.id
        : args.field,
    }

    return update.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{field}', parsedArgs.field.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Contacts\ContactFieldController::update
* @see app/Http/Controllers/Contacts/ContactFieldController.php:39
* @route '/{current_team}/contact-fields/{field}'
*/
update.patch = (args: { current_team: string | { slug: string }, field: number | { id: number } } | [current_team: string | { slug: string }, field: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: update.url(args, options),
    method: 'patch',
})

/**
* @see \App\Http\Controllers\Contacts\ContactFieldController::update
* @see app/Http/Controllers/Contacts/ContactFieldController.php:39
* @route '/{current_team}/contact-fields/{field}'
*/
const updateForm = (args: { current_team: string | { slug: string }, field: number | { id: number } } | [current_team: string | { slug: string }, field: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: update.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'PATCH',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Contacts\ContactFieldController::update
* @see app/Http/Controllers/Contacts/ContactFieldController.php:39
* @route '/{current_team}/contact-fields/{field}'
*/
updateForm.patch = (args: { current_team: string | { slug: string }, field: number | { id: number } } | [current_team: string | { slug: string }, field: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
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
* @see \App\Http\Controllers\Contacts\ContactFieldController::destroy
* @see app/Http/Controllers/Contacts/ContactFieldController.php:58
* @route '/{current_team}/contact-fields/{field}'
*/
export const destroy = (args: { current_team: string | { slug: string }, field: number | { id: number } } | [current_team: string | { slug: string }, field: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

destroy.definition = {
    methods: ["delete"],
    url: '/{current_team}/contact-fields/{field}',
} satisfies RouteDefinition<["delete"]>

/**
* @see \App\Http\Controllers\Contacts\ContactFieldController::destroy
* @see app/Http/Controllers/Contacts/ContactFieldController.php:58
* @route '/{current_team}/contact-fields/{field}'
*/
destroy.url = (args: { current_team: string | { slug: string }, field: number | { id: number } } | [current_team: string | { slug: string }, field: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            field: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        field: typeof args.field === 'object'
        ? args.field.id
        : args.field,
    }

    return destroy.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{field}', parsedArgs.field.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Contacts\ContactFieldController::destroy
* @see app/Http/Controllers/Contacts/ContactFieldController.php:58
* @route '/{current_team}/contact-fields/{field}'
*/
destroy.delete = (args: { current_team: string | { slug: string }, field: number | { id: number } } | [current_team: string | { slug: string }, field: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

/**
* @see \App\Http\Controllers\Contacts\ContactFieldController::destroy
* @see app/Http/Controllers/Contacts/ContactFieldController.php:58
* @route '/{current_team}/contact-fields/{field}'
*/
const destroyForm = (args: { current_team: string | { slug: string }, field: number | { id: number } } | [current_team: string | { slug: string }, field: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: destroy.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Contacts\ContactFieldController::destroy
* @see app/Http/Controllers/Contacts/ContactFieldController.php:58
* @route '/{current_team}/contact-fields/{field}'
*/
destroyForm.delete = (args: { current_team: string | { slug: string }, field: number | { id: number } } | [current_team: string | { slug: string }, field: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: destroy.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

destroy.form = destroyForm

const contactFields = {
    store: Object.assign(store, store),
    update: Object.assign(update, update),
    destroy: Object.assign(destroy, destroy),
}

export default contactFields