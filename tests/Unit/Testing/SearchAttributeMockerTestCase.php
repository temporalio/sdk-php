<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Testing;

use PHPUnit\Framework\ExpectationFailedException;
use Temporal\Testing\SearchAttributeMocker;
use Temporal\Tests\TestCase;
use Temporal\Worker\SearchAttributeInvocationCache\InMemorySearchAttributeInvocationCache;

final class SearchAttributeMockerTestCase extends TestCase
{
    private InMemorySearchAttributeInvocationCache $cache;
    private SearchAttributeMocker $mocker;

    #[\Testo\Lifecycle\BeforeTest]
    protected function setUp(): void
    {
        $this->cache = new InMemorySearchAttributeInvocationCache();
        $this->mocker = new SearchAttributeMocker($this->cache);
    }

    #[\Testo\Test]
    public function testAssertUpsertedAndValue(): void
    {
        $this->cache->recordUpsert('CustomKeyword', ['operation' => 'set', 'type' => 'keyword', 'value' => 'CustomValue']);

        $this->mocker->assertUpserted('CustomKeyword');
        $this->mocker->assertUpsertedValue('CustomKeyword', 'CustomValue');
        \Testo\Assert::true($this->mocker->wasUpserted('CustomKeyword'));
        \Testo\Assert::same($this->mocker->getUpserted('CustomKeyword'), 'CustomValue');
    }

    #[\Testo\Test]
    public function testAssertUpsertedValueIsStrict(): void
    {
        $this->cache->recordUpsert('CustomInt', ['operation' => 'set', 'type' => 'int64', 'value' => 42]);

        $this->mocker->assertUpsertedValue('CustomInt', 42);

        \Testo\Expect::exception(ExpectationFailedException::class);
        $this->mocker->assertUpsertedValue('CustomInt', '42');
    }

    #[\Testo\Test]
    public function testGetUpsertedReturnsRawValue(): void
    {
        $when = new \DateTimeImmutable('2026-07-28T12:00:00.500000+00:00');
        $this->cache->recordUpsert('When', ['operation' => 'set', 'type' => 'datetime', 'value' => $when]);

        \Testo\Assert::same($this->mocker->getUpserted('When'), $when);
        $this->mocker->assertUpsertedValue('When', $when);
    }

    #[\Testo\Test]
    public function testAssertUpsertedValueComparesDatetimeByValue(): void
    {
        $stored = new \DateTimeImmutable('2026-07-28T12:00:00.500000+00:00');
        $this->cache->recordUpsert('When', ['operation' => 'set', 'type' => 'datetime', 'value' => $stored]);

        $expected = new \DateTimeImmutable('2026-07-28T12:00:00.500000+00:00');
        \Testo\Assert::notSame($expected, $stored);
        $this->mocker->assertUpsertedValue('When', $expected);
    }

    #[\Testo\Test]
    public function testAssertUnset(): void
    {
        $this->cache->recordUpsert('Removed', ['operation' => 'unset', 'type' => 'keyword']);

        $this->mocker->assertUnset('Removed');
        \Testo\Assert::true($this->mocker->wasUpserted('Removed'));
        \Testo\Assert::null($this->mocker->getUpserted('Removed'));
    }

    #[\Testo\Test]
    public function testCollisionAndNumericNames(): void
    {
        $this->cache->recordUpsert('index', ['operation' => 'set', 'type' => 'keyword', 'value' => 'idx']);
        $this->cache->recordUpsert('2024', ['operation' => 'set', 'type' => 'keyword', 'value' => 'year']);
        $this->cache->recordUpsert('Other', ['operation' => 'set', 'type' => 'keyword', 'value' => 'o']);

        $this->mocker->assertUpsertedValue('index', 'idx');
        $this->mocker->assertUpsertedValue('2024', 'year');
        \Testo\Assert::true($this->mocker->wasUpserted('index'));

        $all = $this->mocker->getUpsertedAttributes();
        \Testo\Assert::array($all)->hasKeys('index');
        \Testo\Assert::count($all, 3);
    }

    #[\Testo\Test]
    public function testAssertNotUpsertedAndEscapeHatch(): void
    {
        $this->cache->recordUpsert('CustomInt', ['operation' => 'set', 'type' => 'int64', 'value' => 42]);

        $this->mocker->assertNotUpserted('Missing');

        $all = $this->mocker->getUpsertedAttributes();
        \Testo\Assert::array($all)->hasKeys('CustomInt');
        \Testo\Assert::same($all['CustomInt']['value'], 42);
    }

    #[\Testo\Test]
    public function testClear(): void
    {
        $this->cache->recordUpsert('CustomKeyword', ['operation' => 'set', 'type' => 'keyword', 'value' => 'v']);

        $this->mocker->clear();

        \Testo\Assert::false($this->mocker->wasUpserted('CustomKeyword'));
        \Testo\Assert::same($this->mocker->getUpsertedAttributes(), []);
    }
}
