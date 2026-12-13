<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Testing;

use Temporal\Common\SearchAttributes\SearchAttributeKey;
use Temporal\Internal\Transport\Request\UpsertSearchAttributes;
use Temporal\Internal\Transport\Request\UpsertTypedSearchAttributes;
use Temporal\Testing\MockSearchAttributeInterceptor;
use Temporal\Tests\TestCase;
use Temporal\Worker\SearchAttributeInvocationCache\InMemorySearchAttributeInvocationCache;

use function React\Promise\resolve;

final class MockSearchAttributeInterceptorTestCase extends TestCase
{
    private InMemorySearchAttributeInvocationCache $cache;
    private MockSearchAttributeInterceptor $interceptor;

    #[\Testo\Lifecycle\BeforeTest]
    protected function setUp(): void
    {
        $this->cache = new InMemorySearchAttributeInvocationCache();
        $this->interceptor = new MockSearchAttributeInterceptor($this->cache);
    }

    #[\Testo\Test]
    public function testTypedUpsertIsSwallowedAndRecorded(): void
    {
        $request = new UpsertTypedSearchAttributes([
            SearchAttributeKey::forKeyword('CustomKeyword')->valueSet('CustomValue'),
            SearchAttributeKey::forInteger('CustomInt')->valueSet(42),
        ]);

        $nextCalled = false;
        $result = $this->interceptor->handleOutboundRequest(
            $request,
            static function () use (&$nextCalled) {
                $nextCalled = true;
                return resolve('should-not-happen');
            },
        );

        \Testo\Assert::false($nextCalled);

        $resolved = 'unresolved';
        $result->then(static function ($value) use (&$resolved): void {
            $resolved = $value;
        });
        \Testo\Assert::null($resolved);

        \Testo\Assert::true($this->cache->wasUpserted('CustomKeyword'));
        \Testo\Assert::same($this->cache->getUpsert('CustomKeyword')['operation'], 'set');
        \Testo\Assert::same($this->cache->getUpsert('CustomKeyword')['value'], 'CustomValue');
        \Testo\Assert::same($this->cache->getUpsert('CustomInt')['value'], 42);
    }

    #[\Testo\Test]
    public function testTypedUnsetIsRecordedAsUnset(): void
    {
        $request = new UpsertTypedSearchAttributes([
            SearchAttributeKey::forKeyword('Removed')->valueUnset(),
        ]);

        $this->interceptor->handleOutboundRequest($request, static fn() => resolve(null));

        $entry = $this->cache->getUpsert('Removed');
        \Testo\Assert::same($entry['operation'], 'unset');
        \Testo\Assert::array($entry)->doesNotHaveKeys('value');
    }

    #[\Testo\Test]
    public function testDatetimeValueIsStoredRawNotStringified(): void
    {
        $when = new \DateTimeImmutable('2026-07-28T12:00:00.500000+00:00');
        $request = new UpsertTypedSearchAttributes([
            SearchAttributeKey::forDatetime('When')->valueSet($when),
        ]);

        $this->interceptor->handleOutboundRequest($request, static fn() => resolve(null));

        \Testo\Assert::same($this->cache->getUpsert('When')['value'], $when);
    }

    #[\Testo\Test]
    public function testCollisionAndNumericNamesRecordCleanly(): void
    {
        $request = new UpsertTypedSearchAttributes([
            SearchAttributeKey::forKeyword('index')->valueSet('idx'),
            SearchAttributeKey::forKeyword('2024')->valueSet('year'),
            SearchAttributeKey::forKeyword('Other')->valueSet('o'),
        ]);

        $this->interceptor->handleOutboundRequest($request, static fn() => resolve(null));

        \Testo\Assert::same($this->cache->getUpsert('index')['value'], 'idx');
        \Testo\Assert::same($this->cache->getUpsert('2024')['value'], 'year');
        \Testo\Assert::true($this->cache->wasUpserted('index'));
        \Testo\Assert::count($this->cache->all(), 3);
    }

    #[\Testo\Test]
    public function testUntypedUpsertPassesThroughAndForwardsResult(): void
    {
        $request = new UpsertSearchAttributes(['attr1' => 'value']);

        $nextCalled = false;
        $result = $this->interceptor->handleOutboundRequest(
            $request,
            static function ($req) use (&$nextCalled) {
                $nextCalled = true;
                return resolve($req);
            },
        );

        \Testo\Assert::true($nextCalled);
        \Testo\Assert::false($this->cache->wasUpserted('attr1'));

        $forwarded = null;
        $result->then(static function ($value) use (&$forwarded): void {
            $forwarded = $value;
        });
        \Testo\Assert::same($forwarded, $request);
    }
}
