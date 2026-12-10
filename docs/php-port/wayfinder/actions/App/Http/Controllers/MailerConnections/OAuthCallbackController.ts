import { queryParams, type RouteQueryOptions, type RouteDefinition, type RouteFormDefinition } from './../../../../../wayfinder'
/**
* @see \App\Http\Controllers\MailerConnections\OAuthCallbackController::google
* @see app/Http/Controllers/MailerConnections/OAuthCallbackController.php:22
* @route '/oauth/google/callback'
*/
export const google = (options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: google.url(options),
    method: 'get',
})

google.definition = {
    methods: ["get","head"],
    url: '/oauth/google/callback',
} satisfies RouteDefinition<["get","head"]>

/**
* @see \App\Http\Controllers\MailerConnections\OAuthCallbackController::google
* @see app/Http/Controllers/MailerConnections/OAuthCallbackController.php:22
* @route '/oauth/google/callback'
*/
google.url = (options?: RouteQueryOptions) => {
    return google.definition.url + queryParams(options)
}

/**
* @see \App\Http\Controllers\MailerConnections\OAuthCallbackController::google
* @see app/Http/Controllers/MailerConnections/OAuthCallbackController.php:22
* @route '/oauth/google/callback'
*/
google.get = (options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: google.url(options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\MailerConnections\OAuthCallbackController::google
* @see app/Http/Controllers/MailerConnections/OAuthCallbackController.php:22
* @route '/oauth/google/callback'
*/
google.head = (options?: RouteQueryOptions): RouteDefinition<'head'> => ({
    url: google.url(options),
    method: 'head',
})

/**
* @see \App\Http\Controllers\MailerConnections\OAuthCallbackController::google
* @see app/Http/Controllers/MailerConnections/OAuthCallbackController.php:22
* @route '/oauth/google/callback'
*/
const googleForm = (options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: google.url(options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\MailerConnections\OAuthCallbackController::google
* @see app/Http/Controllers/MailerConnections/OAuthCallbackController.php:22
* @route '/oauth/google/callback'
*/
googleForm.get = (options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: google.url(options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\MailerConnections\OAuthCallbackController::google
* @see app/Http/Controllers/MailerConnections/OAuthCallbackController.php:22
* @route '/oauth/google/callback'
*/
googleForm.head = (options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: google.url({
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'HEAD',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'get',
})

google.form = googleForm

/**
* @see \App\Http\Controllers\MailerConnections\OAuthCallbackController::microsoft
* @see app/Http/Controllers/MailerConnections/OAuthCallbackController.php:33
* @route '/oauth/microsoft/callback'
*/
export const microsoft = (options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: microsoft.url(options),
    method: 'get',
})

microsoft.definition = {
    methods: ["get","head"],
    url: '/oauth/microsoft/callback',
} satisfies RouteDefinition<["get","head"]>

/**
* @see \App\Http\Controllers\MailerConnections\OAuthCallbackController::microsoft
* @see app/Http/Controllers/MailerConnections/OAuthCallbackController.php:33
* @route '/oauth/microsoft/callback'
*/
microsoft.url = (options?: RouteQueryOptions) => {
    return microsoft.definition.url + queryParams(options)
}

/**
* @see \App\Http\Controllers\MailerConnections\OAuthCallbackController::microsoft
* @see app/Http/Controllers/MailerConnections/OAuthCallbackController.php:33
* @route '/oauth/microsoft/callback'
*/
microsoft.get = (options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: microsoft.url(options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\MailerConnections\OAuthCallbackController::microsoft
* @see app/Http/Controllers/MailerConnections/OAuthCallbackController.php:33
* @route '/oauth/microsoft/callback'
*/
microsoft.head = (options?: RouteQueryOptions): RouteDefinition<'head'> => ({
    url: microsoft.url(options),
    method: 'head',
})

/**
* @see \App\Http\Controllers\MailerConnections\OAuthCallbackController::microsoft
* @see app/Http/Controllers/MailerConnections/OAuthCallbackController.php:33
* @route '/oauth/microsoft/callback'
*/
const microsoftForm = (options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: microsoft.url(options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\MailerConnections\OAuthCallbackController::microsoft
* @see app/Http/Controllers/MailerConnections/OAuthCallbackController.php:33
* @route '/oauth/microsoft/callback'
*/
microsoftForm.get = (options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: microsoft.url(options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\MailerConnections\OAuthCallbackController::microsoft
* @see app/Http/Controllers/MailerConnections/OAuthCallbackController.php:33
* @route '/oauth/microsoft/callback'
*/
microsoftForm.head = (options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: microsoft.url({
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'HEAD',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'get',
})

microsoft.form = microsoftForm

const OAuthCallbackController = { google, microsoft }

export default OAuthCallbackController