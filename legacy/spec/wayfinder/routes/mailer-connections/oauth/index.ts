import { queryParams, type RouteQueryOptions, type RouteDefinition, type RouteFormDefinition, applyUrlDefaults } from './../../../wayfinder'
import google from './google'
import microsoft from './microsoft'
/**
* @see \App\Http\Controllers\MailerConnections\OAuthRedirectController::__invoke
* @see app/Http/Controllers/MailerConnections/OAuthRedirectController.php:20
* @route '/{current_team}/mailer-connections/oauth/{provider}'
*/
export const redirect = (args: { current_team: string | { slug: string }, provider: string | number } | [current_team: string | { slug: string }, provider: string | number ], options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: redirect.url(args, options),
    method: 'get',
})

redirect.definition = {
    methods: ["get","head"],
    url: '/{current_team}/mailer-connections/oauth/{provider}',
} satisfies RouteDefinition<["get","head"]>

/**
* @see \App\Http\Controllers\MailerConnections\OAuthRedirectController::__invoke
* @see app/Http/Controllers/MailerConnections/OAuthRedirectController.php:20
* @route '/{current_team}/mailer-connections/oauth/{provider}'
*/
redirect.url = (args: { current_team: string | { slug: string }, provider: string | number } | [current_team: string | { slug: string }, provider: string | number ], options?: RouteQueryOptions) => {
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

    return redirect.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{provider}', parsedArgs.provider.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\MailerConnections\OAuthRedirectController::__invoke
* @see app/Http/Controllers/MailerConnections/OAuthRedirectController.php:20
* @route '/{current_team}/mailer-connections/oauth/{provider}'
*/
redirect.get = (args: { current_team: string | { slug: string }, provider: string | number } | [current_team: string | { slug: string }, provider: string | number ], options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: redirect.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\MailerConnections\OAuthRedirectController::__invoke
* @see app/Http/Controllers/MailerConnections/OAuthRedirectController.php:20
* @route '/{current_team}/mailer-connections/oauth/{provider}'
*/
redirect.head = (args: { current_team: string | { slug: string }, provider: string | number } | [current_team: string | { slug: string }, provider: string | number ], options?: RouteQueryOptions): RouteDefinition<'head'> => ({
    url: redirect.url(args, options),
    method: 'head',
})

/**
* @see \App\Http\Controllers\MailerConnections\OAuthRedirectController::__invoke
* @see app/Http/Controllers/MailerConnections/OAuthRedirectController.php:20
* @route '/{current_team}/mailer-connections/oauth/{provider}'
*/
const redirectForm = (args: { current_team: string | { slug: string }, provider: string | number } | [current_team: string | { slug: string }, provider: string | number ], options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: redirect.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\MailerConnections\OAuthRedirectController::__invoke
* @see app/Http/Controllers/MailerConnections/OAuthRedirectController.php:20
* @route '/{current_team}/mailer-connections/oauth/{provider}'
*/
redirectForm.get = (args: { current_team: string | { slug: string }, provider: string | number } | [current_team: string | { slug: string }, provider: string | number ], options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: redirect.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\MailerConnections\OAuthRedirectController::__invoke
* @see app/Http/Controllers/MailerConnections/OAuthRedirectController.php:20
* @route '/{current_team}/mailer-connections/oauth/{provider}'
*/
redirectForm.head = (args: { current_team: string | { slug: string }, provider: string | number } | [current_team: string | { slug: string }, provider: string | number ], options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: redirect.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'HEAD',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'get',
})

redirect.form = redirectForm

const oauth = {
    redirect: Object.assign(redirect, redirect),
    google: Object.assign(google, google),
    microsoft: Object.assign(microsoft, microsoft),
}

export default oauth