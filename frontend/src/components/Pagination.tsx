import { useLocation, useSearchParams } from "react-router-dom";

export function Pagination({ page, totalPages }: { page: number; totalPages: number }) {
  const { state } = useLocation();
  const [params, setParams] = useSearchParams();
  function go(next: number) {
    params.set("page", String(next));
    setParams(params, { replace: true, state });
  }

  if (totalPages <= 1 && page === 1) return null;
  return (
    <footer className="pagination">
      <button disabled={page <= 1} onClick={() => go(page - 1)}>Previous</button>
      <span>Page {page} of {totalPages}</span>
      <button disabled={page >= totalPages} onClick={() => go(page + 1)}>Next</button>
    </footer>
  );
}
