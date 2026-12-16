<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Transport;

use PHPUnit\Framework\Attributes\Test;
use PHPUnit\Framework\TestCase;
use Temporal\Internal\Queue\ArrayQueue;
use Temporal\Internal\Transport\Client;

final class ClientTestCase extends TestCase
{
    #[Test]
    public function destroyReleasesQueue(): void
    {
        $queue = new ArrayQueue();
        $queueReference = \WeakReference::create($queue);
        $client = new Client($queue);
        unset($queue);

        $client->destroy();

        self::assertNull($queueReference->get());
    }
}
