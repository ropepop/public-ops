#!/usr/bin/env python3
"""Jellyfin 12's password flags are placeholders; verify actual login instead."""
import bootstrap


class Api:
    def __init__(self, status=200):
        self.status = status
        self.logged_out = False

    def call(self, method, path, **kwargs):
        if path == '/Users/AuthenticateByName':
            assert kwargs['payload'] == {'Username': 'Media', 'Pw': ''}
            if self.status != 200:
                raise bootstrap.ApiError(method, path, self.status)
            return {'AccessToken': 'test-token', 'User': {'Name': 'Media', 'HasPassword': True}}
        assert path == '/Sessions/Logout'
        self.logged_out = True


api = Api()
assert bootstrap.passwordless_login(api, 'Media') and api.logged_out
assert not bootstrap.passwordless_login(Api(401), 'Media')
try:
    bootstrap.passwordless_login(Api(503), 'Media')
except bootstrap.ApiError:
    pass
else:
    raise AssertionError('service errors must not trigger a password reset')
print('PASS: actual passwordless login, session cleanup, service failures stay failures')
