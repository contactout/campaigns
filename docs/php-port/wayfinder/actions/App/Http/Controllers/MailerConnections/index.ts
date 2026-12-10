import MailerConnectionController from './MailerConnectionController'
import OAuthRedirectController from './OAuthRedirectController'
import OAuthCallbackController from './OAuthCallbackController'

const MailerConnections = {
    MailerConnectionController: Object.assign(MailerConnectionController, MailerConnectionController),
    OAuthRedirectController: Object.assign(OAuthRedirectController, OAuthRedirectController),
    OAuthCallbackController: Object.assign(OAuthCallbackController, OAuthCallbackController),
}

export default MailerConnections