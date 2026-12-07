import { configure } from '@37signals/lexxy';
import '@37signals/lexxy/stylesheets/lexxy.css';

// It must be the same as RICH_TEXT_ATTACHMENT_TAG...
configure({ global: { attachmentTagName: '{attachment_tag}' } });
