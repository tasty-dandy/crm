-- calendarium 0.6 no longer computes the holidays of Equatorial Guinea: no
-- official source gives them.
UPDATE system.countries SET calendar = NULL WHERE calendar = 'Equatorial_Guinea';
