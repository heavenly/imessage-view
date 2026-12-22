export interface ConversationSummary {
  id: number;
  initial: string;
  name: string;
  lastPreview: string;
  relativeDate: string;
  messageCount: number;
  isGroup: boolean;
  hasPhoto: boolean;
}

export interface ConversationsResponse {
  conversations: ConversationSummary[];
  hasMore: boolean;
}

export interface ConversationShell {
  conversationId: number;
  contactInitial: string;
  contactName: string;
  isGroup: boolean;
  primaryContactId: number | null;
  participantCount: number;
  participantSummary: string;
  hasPhoto: boolean;
  focusMessageId: number | null;
  exportParticipants: ExportParticipant[];
}

export interface ExportParticipant {
  contactId: number;
  name: string;
  initial: string;
  hasPhoto: boolean;
}

export interface Attachment {
  id: number;
  mimeType: string | null;
  isImage: boolean;
  isVideo: boolean;
  isAudio: boolean;
  fileExists: boolean;
  displayName: string;
  size: string;
  previewUrl: string;
  thumbnailUrl: string;
  downloadUrl: string;
}

export interface MessageAttachment extends Attachment {
  isSticker: boolean;
}

export interface ListedAttachment extends Attachment {
  date: string;
  syncStatus: string;
  conversationId: number | null;
  conversationName: string | null;
}

export interface Reaction {
  glyph: string;
  title: string;
  isFromMe: boolean;
  isTextual: boolean;
  isHaha: boolean;
}

export interface Message {
  id: number;
  bodyHtml: string | null;
  timeFormatted: string;
  isFromMe: boolean;
  isMediaOnly: boolean;
  isStickerOnly: boolean;
  hasAttachments: boolean;
  mediaAttachments: MessageAttachment[];
  fileAttachments: MessageAttachment[];
  reactions: Reaction[];
  senderName: string | null;
  senderInitial: string | null;
  senderId: number | null;
  hasSenderPhoto: boolean;
}

export interface MessageGroup {
  dateSeparator: string | null;
  isFromMe: boolean;
  hasSenderPhoto: boolean;
  senderId: number | null;
  messages: Message[];
}

export interface MessagesResponse {
  isGroup: boolean;
  conversationId: number;
  page: number;
  hasMore: boolean;
  hasNewer: boolean;
  firstMessageId: number | null;
  lastMessageId: number | null;
  focusId: number | null;
  isEmpty: boolean;
  groups: MessageGroup[];
}

export type SearchConversationResult = Pick<ConversationSummary, "id" | "name" | "initial" | "isGroup" | "hasPhoto">;

export interface SearchMessageResult {
  id: number;
  conversationId: number;
  senderLabel: string;
  conversationLabel: string;
  dateFormatted: string;
  snippet: string;
}

export interface SearchResponse {
  query: string;
  page: number;
  nextPage: number;
  hasMore: boolean;
  conversationResults: SearchConversationResult[];
  messageResults: SearchMessageResult[];
  totalMessageCount?: number;
}

export interface ConversationAttachments {
  attachments: ListedAttachment[];
  page: number;
  hasMore: boolean;
}

export interface AttachmentsResponse {
  attachments: ListedAttachment[];
  filter: string;
  page: number;
  totalPages: number;
  hasPrev: boolean;
  hasNext: boolean;
  totalCount: number;
  imageCount: number;
  videoCount: number;
  audioCount: number;
  otherCount: number;
  syncFilter: string;
}

export interface RecoveryResponse {
  attachments: (Pick<ListedAttachment, "id" | "displayName" | "size" | "syncStatus" | "date" | "conversationName" | "conversationId"> & {
    hasBackup: boolean;
  })[];
  page: number;
  totalPages: number;
  totalMissing: number;
  icloudCount: number;
  backupCount: number;
}

export interface ActivityBar {
  label: string;
  count: number;
  pct: number;
  isPeak: boolean;
}

interface ActivityDay {
  date: string;
  level: number;
  sent: number;
  received: number;
}

export interface ConversationInsights {
  attachmentCount: number;
  contributionGraph: {
    weekdayLabels: string[];
    weeks: { monthLabel: string | null; days: (ActivityDay | null)[] }[];
  };
  avgTheirResponse: string | null;
  avgMyResponse: string | null;
  avgTimeBetween: string | null;
  conversationStartedAt: string | null;
  conversationStartedAgo: string | null;
  groupParticipantStats: {
    contactId: number | null;
    name: string;
    initial: string;
    hasPhoto: boolean;
    messageCount: number;
    percentage: string;
  }[];
  reactionHighlights: {
    title: string;
    glyph: string;
    metric: string;
    messageId: number;
    senderName: string;
    preview: string;
  }[];
  hourlyStats: ActivityBar[];
}

export interface ContactMoment {
  label: string;
  detail: string;
  date: string;
  messageId: number;
}

export interface ContactInsights {
  contactId: number;
  contactName: string;
  contactInitial: string;
  contactHandle: string;
  hasPhoto: boolean;
  conversationLink: string | null;
  insideJokes: ContactMoment[];
  sharedFirsts: ContactMoment[];
  marathons: ContactMoment[];
  sentCount: number;
  receivedCount: number;
  sentRatio: string;
  receivedRatio: string;
  firstMessage: string;
  lastMessage: string;
  longestStreak: number;
  streakLabel: string;
  myStarts: number;
  theirStarts: number;
  myInitiativePct: number;
  myInitiativeLabel: string;
  theirInitiativeLabel: string;
  initiativeSummary: string;
  dayBars: ActivityBar[];
  myReactions: number;
  theirReactions: number;
  trendLabel: string;
  trendSummary: string;
}

export interface FriendLocation {
  handle: string;
  display_name: string;
  initial: string;
  photo_url: string;
  latitude: number;
  longitude: number;
  location_label: string;
  motion_state: string;
  relative_time: string;
  accuracy_label: string;
}

export interface FindMyResponse {
  isConfigured: boolean;
  errorMessage: string;
  updatedAt: string;
  locations: FriendLocation[];
}
