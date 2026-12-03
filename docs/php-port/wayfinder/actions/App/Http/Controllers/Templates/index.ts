import TemplateController from './TemplateController'
import TemplateFolderController from './TemplateFolderController'
import SignatureController from './SignatureController'
import PlaceholderController from './PlaceholderController'

const Templates = {
    TemplateController: Object.assign(TemplateController, TemplateController),
    TemplateFolderController: Object.assign(TemplateFolderController, TemplateFolderController),
    SignatureController: Object.assign(SignatureController, SignatureController),
    PlaceholderController: Object.assign(PlaceholderController, PlaceholderController),
}

export default Templates