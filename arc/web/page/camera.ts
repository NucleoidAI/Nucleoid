export interface Pose {
  yaw: number;
  pitch: number;
}

export interface Basis {
  rightX: number;
  rightZ: number;
  upX: number;
  upY: number;
  upZ: number;
  eyeX: number;
  eyeY: number;
  eyeZ: number;
}

export function basisOf({ yaw, pitch }: Pose): Basis {
  const sinYaw: number = Math.sin(yaw);
  const cosYaw: number = Math.cos(yaw);
  const sinPitch: number = Math.sin(pitch);
  const cosPitch: number = Math.cos(pitch);
  return {
    rightX: cosYaw,
    rightZ: -sinYaw,
    upX: -sinPitch * sinYaw,
    upY: cosPitch,
    upZ: -sinPitch * cosYaw,
    eyeX: sinYaw * cosPitch,
    eyeY: sinPitch,
    eyeZ: cosYaw * cosPitch,
  };
}
