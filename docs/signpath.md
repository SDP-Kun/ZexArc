# SignPath 代码签名

ZexArch 已向 SignPath Foundation 提交开源项目申请。审核通过后，用 SignPath 在 GitHub Actions 中签名：

- `ZexArch.exe`
- `zex-shell-win-<version>.dll`
- `ZexArch.Shell.msix`（Win11 顶层右键菜单）

## 申请信息

- 申请页：https://signpath.org/apply
- 项目：ZexArch / 方寸
- 仓库：https://github.com/SDP-Kun/ZexArc
- 许可证：MIT OR Apache-2.0
- 维护者类型：Individual maintainer(s)
- 构建系统：GitHub Actions
- 证书发布者：SignPath Foundation（不是 ZexArch；开源项目通常接受）

## 需要配置的 GitHub Secrets / Variables

Secrets：

- `SIGNPATH_API_TOKEN`

Variables：

- `SIGNPATH_ORGANIZATION_ID`
- `SIGNPATH_PROJECT_SLUG`
- `SIGNPATH_POLICY_SLUG`
- `SIGNPATH_ARTIFACT_CONFIGURATION_SLUG`
- `SIGNPATH_CERT_SUBJECT`（可选，例如 `CN=SignPath Foundation`；用于对齐 MSIX Publisher）

工作流：[`.github/workflows/release.yml`](../.github/workflows/release.yml)。缺少
`SIGNPATH_API_TOKEN` 时会跳过签名，仍产出未签名构建。

## 工作流片段

审核通过后，在发布工作流里加入（具体 input 名称以 SignPath 控制台生成的示例为准）：

```yaml
- name: Upload unsigned artifacts
  id: upload
  uses: actions/upload-artifact@v4
  with:
    name: zexarch-unsigned
    path: |
      target/release/zex-arch-egui.exe
      target/release/zex_shell_win.dll

- name: Sign with SignPath
  uses: SignPath/github-action-submit-signing-request@v1
  with:
    api-token: ${{ secrets.SIGNPATH_API_TOKEN }}
    organization-id: ${{ vars.SIGNPATH_ORGANIZATION_ID }}
    project-slug: ${{ vars.SIGNPATH_PROJECT_SLUG }}
    signing-policy-slug: ${{ vars.SIGNPATH_POLICY_SLUG }}
    artifact-configuration-slug: ${{ vars.SIGNPATH_ARTIFACT_CONFIGURATION_SLUG }}
    github-artifact-id: ${{ steps.upload.outputs.artifact-id }}
    wait-for-completion: true
    output-artifact-directory: signed
```

签名完成后把 `signed/` 里的 exe / dll 放进绿色包，再生成 MSIX：

```powershell
powershell -File scripts/package-msix.ps1 -CertificateThumbprint <thumbprint>
```

## 本地测试签名

没有 SignPath 证书时，可以生成自签名证书并加入当前用户的受信任存储，仅用于本机验证 MSIX：

```powershell
$cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=ZexArch Dev" `
  -CertStoreLocation Cert:\CurrentUser\My
Export-Certificate -Cert $cert -FilePath target\zexarch-dev.cer
Import-Certificate -FilePath target\zexarch-dev.cer `
  -CertStoreLocation Cert:\CurrentUser\TrustedPeople
powershell -File scripts/package-msix.ps1 -CertificateThumbprint $cert.Thumbprint
```

自签名包不要对外发布；正式 release 必须使用 SignPath 或正式代码签名证书。
