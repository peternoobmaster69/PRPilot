$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($env:WINDOWS_CERTIFICATE) -or
    [string]::IsNullOrWhiteSpace($env:WINDOWS_CERTIFICATE_PASSWORD)) {
  throw "WINDOWS_CERTIFICATE and WINDOWS_CERTIFICATE_PASSWORD are required."
}

$certificateBytes = [Convert]::FromBase64String($env:WINDOWS_CERTIFICATE)
$flags = [System.Security.Cryptography.X509Certificates.X509KeyStorageFlags]::PersistKeySet
$certificate = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new(
  $certificateBytes,
  $env:WINDOWS_CERTIFICATE_PASSWORD,
  $flags
)
$store = [System.Security.Cryptography.X509Certificates.X509Store]::new("My", "CurrentUser")
try {
  $store.Open([System.Security.Cryptography.X509Certificates.OpenFlags]::ReadWrite)
  $store.Add($certificate)
} finally {
  $store.Close()
}

"WINDOWS_CERTIFICATE_THUMBPRINT=$($certificate.Thumbprint)" | Out-File -FilePath $env:GITHUB_ENV -Encoding utf8 -Append
Write-Host "Imported the Windows release certificate into the ephemeral runner."
