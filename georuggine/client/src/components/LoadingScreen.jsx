import "../styles/loadingScreen.css";

function LoadingScreen() {
  return (
    <div className="georuggine-loading">
      <div className="georuggine-loading-content">
        <div className="georuggine-loading-icon">
          G
        </div>

        <h1>GeoRuggine</h1>

        <div
          className="georuggine-loading-spinner"
          role="status"
          aria-label="Caricamento in corso"
        />

        <p>Caricamento...</p>
      </div>
    </div>
  );
}

export default LoadingScreen;
