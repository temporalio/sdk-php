<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Testing;

use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\InvalidArgumentException;
use Temporal\Tests\TestCase;
use Temporal\Worker\ActivityInvocationCache\InMemoryActivityInvocationCache;
use Temporal\Worker\Transport\Command\ServerRequestInterface;

final class ActivityMockerTestCase extends TestCase
{
    private DataConverter $converter;

    #[\Testo\Lifecycle\BeforeTest]
    protected function setUp(): void
    {
        $this->converter = DataConverter::createDefault();
    }

    #[\Testo\Test]
    public function testConsecutiveCompletionsAdvanceAndRepeatLast(): void
    {
        $cache = new InMemoryActivityInvocationCache($this->converter);
        $cache->saveConsecutiveCompletions('SomeActivity.method', ['first', 'second']);

        \Testo\Assert::same($this->executeToValue($cache, []), 'first');
        \Testo\Assert::same($this->executeToValue($cache, []), 'second');
        \Testo\Assert::same($this->executeToValue($cache, []), 'second');
    }

    #[\Testo\Test]
    public function testMatchesByArguments(): void
    {
        $cache = new InMemoryActivityInvocationCache($this->converter);
        $cache->saveCompletionWhen('SomeActivity.method', ['a'], 'result-a');
        $cache->saveCompletionWhen('SomeActivity.method', ['b'], 'result-b');

        \Testo\Assert::same($this->executeToValue($cache, ['a']), 'result-a');
        \Testo\Assert::same($this->executeToValue($cache, ['b']), 'result-b');
    }

    #[\Testo\Test]
    public function testUnmatchedArgumentsReject(): void
    {
        $cache = new InMemoryActivityInvocationCache($this->converter);
        $cache->saveCompletionWhen('SomeActivity.method', ['a'], 'result-a');

        $caught = null;
        $cache->execute($this->invokeActivityRequest(['c']))->then(
            static fn() => \Testo\Assert::fail('unmatched arguments must reject'),
            static function (\Throwable $error) use (&$caught): void {
                $caught = $error;
            },
        );

        \Testo\Assert::instanceOf($caught, InvalidArgumentException::class);
        \Testo\Assert::string($caught->getMessage())->contains('No matching expectation');
    }

    #[\Testo\Test]
    public function testLocalActivityRequestIsHandled(): void
    {
        $cache = new InMemoryActivityInvocationCache($this->converter);
        $cache->saveCompletion('JustLocalActivity.echo', 'mocked');

        $local = \JMac\Testing\Double::for(ServerRequestInterface::class);
        $local->allows('getName')->returns('InvokeLocalActivity');
        $local->allows('getOptions')->returns(['name' => 'JustLocalActivity.echo']);

        \Testo\Assert::true($cache->canHandle($local));
    }

    /**
     * @param list<mixed> $args
     */
    private function executeToValue(InMemoryActivityInvocationCache $cache, array $args): mixed
    {
        $captured = null;
        EncodedValues::decodePromise($cache->execute($this->invokeActivityRequest($args)), 'string')
            ->then(static function ($value) use (&$captured): void {
                $captured = $value;
            });

        return $captured;
    }

    /**
     * @param list<mixed> $args
     */
    private function invokeActivityRequest(array $args): ServerRequestInterface
    {
        $request = \JMac\Testing\Double::for(ServerRequestInterface::class);
        $request->allows('getName')->returns('InvokeActivity');
        $request->allows('getOptions')->returns(['name' => 'SomeActivity.method']);
        $request->allows('getPayloads')->returns(EncodedValues::fromValues($args, $this->converter));

        return $request;
    }
}
