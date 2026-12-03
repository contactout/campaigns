import { queryParams, type RouteQueryOptions, type RouteDefinition, type RouteFormDefinition, applyUrlDefaults } from './../../wayfinder'
import contacts from './contacts'
/**
* @see \App\Http\Controllers\Contacts\ContactListController::store
* @see app/Http/Controllers/Contacts/ContactListController.php:27
* @route '/{current_team}/lists'
*/
export const store = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

store.definition = {
    methods: ["post"],
    url: '/{current_team}/lists',
} satisfies RouteDefinition<["post"]>

/**
* @see \App\Http\Controllers\Contacts\ContactListController::store
* @see app/Http/Controllers/Contacts/ContactListController.php:27
* @route '/{current_team}/lists'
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
* @see \App\Http\Controllers\Contacts\ContactListController::store
* @see app/Http/Controllers/Contacts/ContactListController.php:27
* @route '/{current_team}/lists'
*/
store.post = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Contacts\ContactListController::store
* @see app/Http/Controllers/Contacts/ContactListController.php:27
* @route '/{current_team}/lists'
*/
const storeForm = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Contacts\ContactListController::store
* @see app/Http/Controllers/Contacts/ContactListController.php:27
* @route '/{current_team}/lists'
*/
storeForm.post = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

store.form = storeForm

/**
* @see \App\Http\Controllers\Contacts\ContactListController::update
* @see app/Http/Controllers/Contacts/ContactListController.php:46
* @route '/{current_team}/lists/{list}'
*/
export const update = (args: { current_team: string | { slug: string }, list: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: update.url(args, options),
    method: 'patch',
})

update.definition = {
    methods: ["patch"],
    url: '/{current_team}/lists/{list}',
} satisfies RouteDefinition<["patch"]>

/**
* @see \App\Http\Controllers\Contacts\ContactListController::update
* @see app/Http/Controllers/Contacts/ContactListController.php:46
* @route '/{current_team}/lists/{list}'
*/
update.url = (args: { current_team: string | { slug: string }, list: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            list: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        list: typeof args.list === 'object'
        ? args.list.id
        : args.list,
    }

    return update.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{list}', parsedArgs.list.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Contacts\ContactListController::update
* @see app/Http/Controllers/Contacts/ContactListController.php:46
* @route '/{current_team}/lists/{list}'
*/
update.patch = (args: { current_team: string | { slug: string }, list: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: update.url(args, options),
    method: 'patch',
})

/**
* @see \App\Http\Controllers\Contacts\ContactListController::update
* @see app/Http/Controllers/Contacts/ContactListController.php:46
* @route '/{current_team}/lists/{list}'
*/
const updateForm = (args: { current_team: string | { slug: string }, list: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: update.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'PATCH',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Contacts\ContactListController::update
* @see app/Http/Controllers/Contacts/ContactListController.php:46
* @route '/{current_team}/lists/{list}'
*/
updateForm.patch = (args: { current_team: string | { slug: string }, list: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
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
* @see \App\Http\Controllers\Contacts\ContactListController::destroy
* @see app/Http/Controllers/Contacts/ContactListController.php:66
* @route '/{current_team}/lists/{list}'
*/
export const destroy = (args: { current_team: string | { slug: string }, list: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

destroy.definition = {
    methods: ["delete"],
    url: '/{current_team}/lists/{list}',
} satisfies RouteDefinition<["delete"]>

/**
* @see \App\Http\Controllers\Contacts\ContactListController::destroy
* @see app/Http/Controllers/Contacts/ContactListController.php:66
* @route '/{current_team}/lists/{list}'
*/
destroy.url = (args: { current_team: string | { slug: string }, list: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            list: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        list: typeof args.list === 'object'
        ? args.list.id
        : args.list,
    }

    return destroy.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{list}', parsedArgs.list.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Contacts\ContactListController::destroy
* @see app/Http/Controllers/Contacts/ContactListController.php:66
* @route '/{current_team}/lists/{list}'
*/
destroy.delete = (args: { current_team: string | { slug: string }, list: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

/**
* @see \App\Http\Controllers\Contacts\ContactListController::destroy
* @see app/Http/Controllers/Contacts/ContactListController.php:66
* @route '/{current_team}/lists/{list}'
*/
const destroyForm = (args: { current_team: string | { slug: string }, list: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: destroy.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Contacts\ContactListController::destroy
* @see app/Http/Controllers/Contacts/ContactListController.php:66
* @route '/{current_team}/lists/{list}'
*/
destroyForm.delete = (args: { current_team: string | { slug: string }, list: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: destroy.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

destroy.form = destroyForm

const lists = {
    store: Object.assign(store, store),
    update: Object.assign(update, update),
    destroy: Object.assign(destroy, destroy),
    contacts: Object.assign(contacts, contacts),
}

export default lists