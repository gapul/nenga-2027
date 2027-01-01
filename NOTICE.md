# New Year 2027 — Usage Notes, Disclaimer, and Privacy Policy

This page summarizes the usage notes, disclaimer, and privacy policy for "New Year 2027," a New Year's card project operated by gapul (established January 1, 2027). It is provided for informational purposes only; accessing or using this project does not constitute agreement to any terms.

Delivery via SSH and curl is scheduled to remain available until 00:00 JST on January 8, 2027. The web version is planned to remain available thereafter.

## Usage Notes

Commands shown on screen within the project are visual effects only. Because SSH and curl delivery use terminal control sequences to clear the screen, run them in a new tab or window to avoid losing ongoing work, and use an up-to-date terminal application. Do not pass the contents of the HTTP guide page or the output from SSH or curl directly to a shell for execution. If you are uncomfortable running this in a terminal, please use the web version instead.

When connecting via SSH, verify that the server's ED25519 host key matches `SHA256:ss2KO91Fu4xRqU6w4D2Y5+lQyg6GEs2yGejDESNVOrQ`. If you see a key mismatch or similar warning, or if you are prompted for a password, disconnect immediately. Disabling forwarding features such as port forwarding and agent forwarding is also recommended when connecting via SSH.

## Disclaimer

This project is provided free of charge and may be suspended, modified, or discontinued without notice. No warranties of any kind are made regarding its operation or security.

The operator is not liable for any damages arising from the use of or inability to use this project due to causes not attributable to the operator. Nothing in this notice excludes any liability imposed on the operator under applicable law.

## Privacy Policy

This project processes information necessary for connections in order to deliver the project, understand usage, prevent abuse, and respond to incidents.

SSH delivery, redirects from the old URL, and the HTTP guide page running on Google Cloud process client IP addresses, but raw IP addresses are not recorded in application logs. Instead, a daily rotating identifier generated with a keyed hash of the date and IP address is recorded along with the session ID, timestamp, outcome, duration, and transfer volume. For SSH connections, terminal rows, columns, and frame count are also recorded. The dedicated journal storing these records is configured with a 7-day retention period and a 32 MB limit, though actual retention and storage size may vary due to log rotation.

The web version and curl delivery running on Cloudflare Workers process client IP addresses, request information, and optional terminal dimensions sent when using curl. No custom access logs are stored; only aggregated statistics are used. This project does not use its own cookies, advertisements, or third-party analytics tags.

Separately, the underlying cloud providers may record and process traffic logs and related data in accordance with their own policies and retention periods. For details, see the [Cloudflare Privacy Policy](https://www.cloudflare.com/privacypolicy/) and the [Google Cloud Privacy Notice](https://cloud.google.com/terms/cloud-privacy-notice).

## Contact

For inquiries about this project, removal requests, or security reports, please contact [the author's X account (@gapul1729)](https://x.com/gapul1729). When reaching out, do not include personal information or vulnerability details in public spaces such as replies.
