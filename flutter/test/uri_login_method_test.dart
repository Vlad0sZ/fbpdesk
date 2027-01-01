import 'package:flutter_hbb/common.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('web connection links preserve the display name as one argument', () {
    const name = 'Касса №2 & склад, "#1" + 10%';
    final uri = Uri(
      scheme: 'fbpdesk',
      host: 'connection',
      path: '/new/123456789',
      query: 'password=provided&display-name=${Uri.encodeQueryComponent(name)}',
    );
    expect(urlLinkToCmdArgs(uri), [
      '--connect',
      '123456789',
      '--password',
      'provided',
      '--display-name',
      name,
    ]);
  });

  test('links without a display name keep the default connection arguments', () {
    for (final query in ['', '?display-name=+++']) {
      expect(
        urlLinkToCmdArgs(Uri.parse('fbpdesk://connection/new/123456789$query')),
        ['--connect', '123456789'],
      );
    }
  });

  test('request-approval links preserve their connection type', () {
    for (final type in [
      'connect',
      'play',
      'file-transfer',
      'view-camera',
      'port-forward',
      'rdp',
      'terminal',
      'terminal-admin',
    ]) {
      expect(
        urlLinkToCmdArgs(
            Uri.parse('rustdesk://$type/123456789?request-approval=true')),
        ['--$type', '123456789', '--request-approval'],
      );
    }
    expect(
      urlLinkToCmdArgs(Uri.parse('rustdesk://123456789?request-approval=true')),
      ['--connect', '123456789', '--request-approval'],
    );
  });

  test('omitted and empty passwords retain automatic login', () {
    expect(urlLinkToCmdArgs(Uri.parse('rustdesk://123456789')),
        ['--connect', '123456789']);
    for (final query in ['password=', 'password=&request-approval=false']) {
      expect(urlLinkToCmdArgs(Uri.parse('rustdesk://123456789?$query')),
          ['--connect', '123456789', '--password', '']);
    }
  });

  test('request-approval ignores an explicit password in either order', () {
    for (final query in [
      'password=provided&request-approval=true',
      'request-approval=true&password=provided',
    ]) {
      expect(urlLinkToCmdArgs(Uri.parse('rustdesk://123456789?$query')),
          ['--connect', '123456789', '--request-approval']);
    }
  });
}
