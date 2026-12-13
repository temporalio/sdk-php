<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Worker;

use Temporal\Worker\ServiceCredentials;

class ServiceCredentialsTestCase
{
    #[\Testo\Test]
    public function testWithApiKeyImmutability()
    {
        $dto = ServiceCredentials::create();

        $new = $dto->withApiKey('test');

        \Testo\Assert::notSame($new, $dto);
        \Testo\Assert::same($new->apiKey, 'test');
        \Testo\Assert::same($dto->apiKey, '');
    }
}
