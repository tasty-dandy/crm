/** Where the device is. The browser asks the person, on behalf of the CRM. */
export const readPosition = () =>
  new Promise<{ latitude: number; longitude: number; accuracy: number }>((resolve, reject) => {
    navigator.geolocation.getCurrentPosition(
      ({ coords: { latitude, longitude, accuracy } }) => resolve({ latitude, longitude, accuracy }),
      reject,
      { timeout: 20_000, maximumAge: 60_000 },
    );
  });
