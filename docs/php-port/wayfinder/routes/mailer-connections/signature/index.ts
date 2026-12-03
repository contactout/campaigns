import { queryParams, type RouteQueryOptions, type RouteDefinition, type RouteFormDefinition, applyUrlDefaults } from './../../../wayfinder'
/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::update
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:128
* @route '/{current_team}/mailer-connections/{mailerConnection}/signature'
*/
export const update = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'put'> => ({
    url: update.url(args, options),
    method: 'put',
})

update.definition = {
    methods: ["put"],
    url: '/{current_team}/mailer-connections/{mailerConnection}/signature',
} satisfies RouteDefinition<["put"]>

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::update
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:128
* @route '/{current_team}/mailer-connections/{mailerConnection}/signature'
*/
update.url = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            mailerConnection: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        mailerConnection: typeof args.mailerConnection === 'object'
        ? args.mailerConnection.id
        : args.mailerConnection,
    }

    return update.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{mailerConnection}', parsedArgs.mailerConnection.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::update
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:128
* @route '/{current_team}/mailer-connections/{mailerConnection}/signature'
*/
update.put = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'put'> => ({
    url: update.url(args, options),
    method: 'put',
})

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::update
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:128
* @route '/{current_team}/mailer-connections/{mailerConnection}/signature'
*/
const updateForm = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: update.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'PUT',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::update
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:128
* @route '/{current_team}/mailer-connections/{mailerConnection}/signature'
*/
updateForm.put = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: update.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'PUT',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

update.form = updateForm

const signature = {
    update: Object.assign(update, update),
}

export default signature