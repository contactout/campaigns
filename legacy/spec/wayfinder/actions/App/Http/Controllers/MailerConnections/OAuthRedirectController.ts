import { queryParams, type RouteQueryOptions, type RouteDefinition, type RouteFormDefinition, applyUrlDefaults } from './../../../../../wayfinder'
/**
* @see \App\Http\Controllers\MailerConnections\OAuthRedirectController::__invoke
* @see app/Http/Controllers/MailerConnections/OAuthRedirectController.php:20
* @route '/{current_team}/mailer-connections/oauth/{provider}'
*/
const OAuthRedirectController = (args: { current_team: string | { slug: string }, provider: string | number } | [current_team: string | { slug: string }, provider: string | number ], options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: OAuthRedirectController.url(args, options),
    method: 'get',
})

OAuthRedirectController.definition = {
    methods: ["get","head"],
    url: '/{current_team}/mailer-connections/oauth/{provider}',
} satisfies RouteDefinition<["get","head"]>

/**
* @see \App\Http\Controllers\MailerConnections\OAuthRedirectController::__invoke
* @see app/Http/Controllers/MailerConnections/OAuthRedirectController.php:20
* @route '/{current_team}/mailer-connections/oauth/{provider}'
*/
OAuthRedirectController.url = (args: { current_team: string | { slug: string }, provider: string | number } | [current_team: string | { slug: string }, provider: string | number ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            provider: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        provider: args.provider,
    }

    return OAuthRedirectController.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{provider}', parsedArgs.provider.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\MailerConnections\OAuthRedirectController::__invoke
* @see app/Http/Controllers/MailerConnections/OAuthRedirectController.php:20
* @route '/{current_team}/mailer-connections/oauth/{provider}'
*/
OAuthRedirectController.get = (args: { current_team: string | { slug: string }, provider: string | number } | [current_team: string | { slug: string }, provider: string | number ], options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: OAuthRedirectController.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\MailerConnections\OAuthRedirectController::__invoke
* @see app/Http/Controllers/MailerConnections/OAuthRedirectController.php:20
* @route '/{current_team}/mailer-connections/oauth/{provider}'
*/
OAuthRedirectController.head = (args: { current_team: string | { slug: string }, provider: string | number } | [current_team: string | { slug: string }, provider: string | number ], options?: RouteQueryOptions): RouteDefinition<'head'> => ({
    url: OAuthRedirectController.url(args, options),
    method: 'head',
})

/**
* @see \App\Http\Controllers\MailerConnections\OAuthRedirectController::__invoke
* @see app/Http/Controllers/MailerConnections/OAuthRedirectController.php:20
* @route '/{current_team}/mailer-connections/oauth/{provider}'
*/
const OAuthRedirectControllerForm = (args: { current_team: string | { slug: string }, provider: string | number } | [current_team: string | { slug: string }, provider: string | number ], options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: OAuthRedirectController.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\MailerConnections\OAuthRedirectController::__invoke
* @see app/Http/Controllers/MailerConnections/OAuthRedirectController.php:20
* @route '/{current_team}/mailer-connections/oauth/{provider}'
*/
OAuthRedirectControllerForm.get = (args: { current_team: string | { slug: string }, provider: string | number } | [current_team: string | { slug: string }, provider: string | number ], options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: OAuthRedirectController.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\MailerConnections\OAuthRedirectController::__invoke
* @see app/Http/Controllers/MailerConnections/OAuthRedirectController.php:20
* @route '/{current_team}/mailer-connections/oauth/{provider}'
*/
OAuthRedirectControllerForm.head = (args: { current_team: string | { slug: string }, provider: string | number } | [current_team: string | { slug: string }, provider: string | number ], options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: OAuthRedirectController.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'HEAD',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'get',
})

OAuthRedirectController.form = OAuthRedirectControllerForm

export default OAuthRedirectController