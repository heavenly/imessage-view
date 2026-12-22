import { Navigate, Route, Routes } from "react-router-dom";

import { AppShell } from "./components/AppShell";
import { AttachmentsPage } from "./pages/AttachmentsPage";
import { ContactPage } from "./pages/ContactPage";
import { ConversationPage } from "./pages/ConversationPage";
import { FindMyPage } from "./pages/FindMyPage";
import { RecoveryPage } from "./pages/RecoveryPage";
import { SearchPage } from "./pages/SearchPage";

export function App() {
  return (
    <Routes>
      <Route element={<AppShell />}>
        <Route index element={<ConversationPage />} />
        <Route path="conversations/:conversationId" element={<ConversationPage />} />
        <Route path="search" element={<SearchPage />} />
        <Route path="attachments" element={<AttachmentsPage />} />
        <Route path="contacts/:contactId" element={<ContactPage />} />
        <Route path="findmy" element={<FindMyPage />} />
        <Route path="recovery" element={<RecoveryPage />} />
        <Route path="*" element={<Navigate to="/" replace />} />
      </Route>
    </Routes>
  );
}
