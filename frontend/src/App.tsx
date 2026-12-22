import { Navigate, Route, Routes, useLocation, useNavigate } from "react-router-dom";

import { AppShell } from "./components/AppShell";
import { Modal } from "./components/Modal";
import { Attachments } from "./pages/AttachmentsPage";
import { ContactPage } from "./pages/ContactPage";
import { ConversationPage } from "./pages/ConversationPage";
import { FindMyPage } from "./pages/FindMyPage";
import { Recovery } from "./pages/RecoveryPage";

export function App() {
  const location = useLocation();
  const navigate = useNavigate();
  const library = location.pathname === "/attachments";
  const utility = library || location.pathname === "/recovery";
  const background = location.state?.background;

  function closeUtility() {
    if (background) navigate(-1);
    else navigate("/", { replace: true });
  }

  return (
    <>
      <Routes location={utility ? background ?? "/" : location}>
        <Route element={<AppShell />}>
          <Route index element={<ConversationPage />} />
          <Route path="conversations/:conversationId" element={<ConversationPage />} />
          <Route path="contacts/:contactId" element={<ContactPage />} />
          <Route path="findmy" element={<FindMyPage />} />
        </Route>
        <Route path="search" element={
          <Navigate to={{ pathname: "/", search: location.search }} replace state={{ focusSearch: true }} />
        } />
        <Route path="*" element={<Navigate to="/" replace />} />
      </Routes>
      {utility && (
        <Modal title={library ? "All attachments" : "Attachment recovery"} onClose={closeUtility}>
          {library ? <Attachments /> : <Recovery />}
        </Modal>
      )}
    </>
  );
}
