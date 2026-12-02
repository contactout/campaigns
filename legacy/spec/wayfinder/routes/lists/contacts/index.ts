import { queryParams, type RouteQueryOptions, type RouteDefinition, type RouteFormDefinition, applyUrlDefaults } from './../../../wayfinder'
/**
* @see \App\Http\Controllers\Contacts\ContactListController::attach
* @see app/Http/Controllers/Contacts/ContactListController.php:82
* @route '/{current_team}/lists/{list}/contacts'
*/
export const attach = (args: { current_team: string | { slug: string }, list: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: attach.url(args, options),
    method: 'post',
})

attach.definition = {
    methods: ["post"],
    url: '/{current_team}/lists/{list}/contacts',
} satisfies RouteDefinition<["post"]>

/**
* @see \App\Http\Controllers\Contacts\ContactListController::attach
* @see app/Http/Controllers/Contacts/ContactListController.php:82
* @route '/{current_team}/lists/{list}/contacts'
*/
attach.url = (args: { current_team: string | { slug: string }, list: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number } ], options?: RouteQueryOptions) => {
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

    return attach.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{list}', parsedArgs.list.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Contacts\ContactListController::attach
* @see app/Http/Controllers/Contacts/ContactListController.php:82
* @route '/{current_team}/lists/{list}/contacts'
*/
attach.post = (args: { current_team: string | { slug: string }, list: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: attach.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Contacts\ContactListController::attach
* @see app/Http/Controllers/Contacts/ContactListController.php:82
* @route '/{current_team}/lists/{list}/contacts'
*/
const attachForm = (args: { current_team: string | { slug: string }, list: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: attach.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Contacts\ContactListController::attach
* @see app/Http/Controllers/Contacts/ContactListController.php:82
* @route '/{current_team}/lists/{list}/contacts'
*/
attachForm.post = (args: { current_team: string | { slug: string }, list: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: attach.url(args, options),
    method: 'post',
})

attach.form = attachForm

/**
* @see \App\Http\Controllers\Contacts\ContactListController::detach
* @see app/Http/Controllers/Contacts/ContactListController.php:111
* @route '/{current_team}/lists/{list}/contacts/{contact}'
*/
export const detach = (args: { current_team: string | { slug: string }, list: number | { id: number }, contact: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: detach.url(args, options),
    method: 'delete',
})

detach.definition = {
    methods: ["delete"],
    url: '/{current_team}/lists/{list}/contacts/{contact}',
} satisfies RouteDefinition<["delete"]>

/**
* @see \App\Http\Controllers\Contacts\ContactListController::detach
* @see app/Http/Controllers/Contacts/ContactListController.php:111
* @route '/{current_team}/lists/{list}/contacts/{contact}'
*/
detach.url = (args: { current_team: string | { slug: string }, list: number | { id: number }, contact: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number }, contact: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            list: args[1],
            contact: args[2],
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
        contact: typeof args.contact === 'object'
        ? args.contact.id
        : args.contact,
    }

    return detach.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{list}', parsedArgs.list.toString())
            .replace('{contact}', parsedArgs.contact.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Contacts\ContactListController::detach
* @see app/Http/Controllers/Contacts/ContactListController.php:111
* @route '/{current_team}/lists/{list}/contacts/{contact}'
*/
detach.delete = (args: { current_team: string | { slug: string }, list: number | { id: number }, contact: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: detach.url(args, options),
    method: 'delete',
})

/**
* @see \App\Http\Controllers\Contacts\ContactListController::detach
* @see app/Http/Controllers/Contacts/ContactListController.php:111
* @route '/{current_team}/lists/{list}/contacts/{contact}'
*/
const detachForm = (args: { current_team: string | { slug: string }, list: number | { id: number }, contact: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: detach.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Contacts\ContactListController::detach
* @see app/Http/Controllers/Contacts/ContactListController.php:111
* @route '/{current_team}/lists/{list}/contacts/{contact}'
*/
detachForm.delete = (args: { current_team: string | { slug: string }, list: number | { id: number }, contact: number | { id: number } } | [current_team: string | { slug: string }, list: number | { id: number }, contact: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: detach.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

detach.form = detachForm

const contacts = {
    attach: Object.assign(attach, attach),
    detach: Object.assign(detach, detach),
}

export default contacts