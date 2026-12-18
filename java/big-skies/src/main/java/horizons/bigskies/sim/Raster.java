package horizons.bigskies.sim;

/**
 * A grid being drawn, and the sums for the summary of the sky past its edge. Ports {@code Raster} of
 * {@code skies/mod/src/sim.rs}: Rust's {@code origin: (f64, f64)} is {@link #originX}, {@link #originZ}.
 */
public final class Raster {
	public double originX;
	public double originZ;
	int row;
	final float[] ring = new float[8];
	float n;
	float wsum;
	float maxTop;
	float highSum;
	float highW;
	float freeze;
	float warm;

	public Raster() {}

	/** The next row to draw (G once the grid is whole). */
	public int row() {
		return row;
	}
}
