import { render, screen } from '@testing-library/react';
import App from './App';

test('redirects a logged-out visitor to the login page', () => {
  render(<App />);
  expect(screen.getByRole('heading', { name: /log in/i })).toBeInTheDocument();
});
