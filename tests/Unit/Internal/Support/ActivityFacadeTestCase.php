<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Support;

use Temporal\Activity;
use Temporal\Exception\OutOfContextException;

class ActivityFacadeTestCase
{
    #[\Testo\Lifecycle\BeforeTest]
    protected function setUp(): void
    {
        // These methods are about being outside a context; make sure the process really is.
        Activity::setCurrentContext(null);
    }

    /**
     * @return iterable<string, array{callable}>
     */
    public static function outOfContextMethods(): iterable
    {
        yield 'getCurrentContext' => [
            static fn() => Activity::getCurrentContext(),
        ];

        yield 'getInfo' => [
            static fn() => Activity::getInfo(),
        ];

        yield 'getInput' => [
            static fn() => Activity::getInput(),
        ];

        yield 'hasHeartbeatDetails' => [
            static fn() => Activity::hasHeartbeatDetails(),
        ];

        yield 'getHeartbeatDetails' => [
            static fn() => Activity::getHeartbeatDetails(),
        ];

        yield 'getCancellationDetails' => [
            static fn() => Activity::getCancellationDetails(),
        ];

        yield 'doNotCompleteOnReturn' => [
            static fn() => Activity::doNotCompleteOnReturn(),
        ];

        yield 'heartbeat' => [
            static fn() => Activity::heartbeat('test'),
        ];

        yield 'getInstance' => [
            static fn() => Activity::getInstance(),
        ];
    }

    #[\Testo\Test]
    #[\Testo\Data\DataProvider('outOfContextMethods')]
    public function throwsOutOfContextException(callable $method): void
    {
        \Testo\Expect::exception(OutOfContextException::class)->withMessageContaining('The Activity facade can only be used in the context of an activity execution.');

        $method();
    }
}
