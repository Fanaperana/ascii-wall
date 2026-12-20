import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { ConfirmProvider } from '@/components/ui/confirm';
import { ErrorBoundary } from '@/components/ui/error-boundary';
import { ToastProvider } from '@/components/ui/toast';
import { TooltipProvider } from '@/components/ui/tooltip';
import { applyFont, applyTheme, storedFont, storedTheme } from '@/lib/theme';
import './index.css';
import App from './App';

applyTheme(storedTheme());
applyFont(storedFont());
matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => applyTheme(storedTheme()));

const root = document.getElementById('root');
if (root)
  createRoot(root).render(
    <StrictMode>
      <TooltipProvider>
        <ToastProvider>
          <ConfirmProvider>
            <ErrorBoundary resetKey="app" onHome={() => location.reload()}>
              <App />
            </ErrorBoundary>
          </ConfirmProvider>
        </ToastProvider>
      </TooltipProvider>
    </StrictMode>,
  );
