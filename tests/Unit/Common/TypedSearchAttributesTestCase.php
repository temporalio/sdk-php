<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Common;

use Temporal\Common\SearchAttributes\SearchAttributeKey;
use Temporal\Common\SearchAttributes\ValueType;
use Temporal\Common\TypedSearchAttributes;

class TypedSearchAttributesTestCase
{
    #[\Testo\Test]
    public function testCount(): void
    {
        $collection1 = TypedSearchAttributes::empty();
        $collection2 = $collection1->withValue(SearchAttributeKey::forBool('name1'), true);
        $collection3 = $collection2->withValue(SearchAttributeKey::forBool('name2'), false);

        \Testo\Assert::count($collection1, 0);
        \Testo\Assert::count($collection2, 1);
        \Testo\Assert::count($collection3, 2);
    }

    #[\Testo\Test]
    public function testWithoutValueImmutability(): void
    {
        $collection1 = TypedSearchAttributes::empty();
        $collection2 = $collection1->withValue(SearchAttributeKey::forBool('name1'), true);
        $collection3 = $collection2->withoutValue(SearchAttributeKey::forBool('name1'));
        $collection4 = $collection3->withoutValue(SearchAttributeKey::forBool('name1'));

        \Testo\Assert::notSame($collection2, $collection1);
        \Testo\Assert::notSame($collection3, $collection2);
        \Testo\Assert::notSame($collection3, $collection1);
        \Testo\Assert::notSame($collection4, $collection3);

        \Testo\Assert::false($collection1->hasKey(SearchAttributeKey::forBool('name1')));
        \Testo\Assert::true($collection2->hasKey(SearchAttributeKey::forBool('name1')));
        \Testo\Assert::false($collection2->hasKey(SearchAttributeKey::forBool('name2')));
        \Testo\Assert::false($collection3->hasKey(SearchAttributeKey::forBool('name1')));
    }

    #[\Testo\Test]
    public function testWithValueImmutability(): void
    {
        $collection1 = TypedSearchAttributes::empty();
        $collection2 = $collection1->withValue(SearchAttributeKey::forBool('name1'), true);
        $collection3 = $collection2->withValue(SearchAttributeKey::forBool('name2'), false);

        \Testo\Assert::notSame($collection2, $collection1);
        \Testo\Assert::notSame($collection3, $collection2);
        \Testo\Assert::notSame($collection3, $collection1);

        \Testo\Assert::false($collection1->hasKey(SearchAttributeKey::forBool('name1')));
        \Testo\Assert::true($collection2->hasKey(SearchAttributeKey::forBool('name1')));
        \Testo\Assert::false($collection2->hasKey(SearchAttributeKey::forBool('name2')));
        \Testo\Assert::true($collection3->hasKey(SearchAttributeKey::forBool('name1')));
        \Testo\Assert::true($collection3->hasKey(SearchAttributeKey::forBool('name2')));
    }

    #[\Testo\Test]
    public function testWithValueOverride(): void
    {
        $collection = TypedSearchAttributes::empty()
            ->withValue(SearchAttributeKey::forBool('name2'), false)
            ->withValue(SearchAttributeKey::forBool('name2'), true);

        \Testo\Assert::count($collection, 1);
        \Testo\Assert::true($collection->offsetGet('name2'));
    }

    #[\Testo\Test]
    public function testWithUntypedValueImmutability(): void
    {
        $collection1 = TypedSearchAttributes::empty();
        $collection2 = $collection1->withUntypedValue('name1', true);
        $collection3 = $collection2->withUntypedValue('name2', false);

        \Testo\Assert::notSame($collection2, $collection1);
        \Testo\Assert::notSame($collection3, $collection2);
        \Testo\Assert::notSame($collection3, $collection1);

        \Testo\Assert::false($collection1->hasKey(SearchAttributeKey::forBool('name1')));
        \Testo\Assert::true($collection2->hasKey(SearchAttributeKey::forBool('name1')));
        \Testo\Assert::false($collection2->hasKey(SearchAttributeKey::forBool('name2')));
        \Testo\Assert::true($collection3->hasKey(SearchAttributeKey::forBool('name1')));
        \Testo\Assert::true($collection3->hasKey(SearchAttributeKey::forBool('name2')));
    }

    #[\Testo\Test]
    public function testIteratorAggregate(): void
    {
        $collection = TypedSearchAttributes::empty()
            ->withValue(SearchAttributeKey::forBool('name1'), true)
            ->withValue(SearchAttributeKey::forBool('name2'), false)
            ->withValue(SearchAttributeKey::forInteger('name3'), 42);

        foreach ($collection as $key => $value) {
            \Testo\Assert::instanceOf($key, SearchAttributeKey::class);
            \Testo\Assert::true(\is_scalar($value));
        }

        \Testo\Assert::same(\iterator_to_array($collection, false), [true, false, 42]);
    }

    #[\Testo\Test]
    public function testOffsetGet(): void
    {
        $collection1 = TypedSearchAttributes::empty();
        $collection2 = $collection1->withValue(SearchAttributeKey::forBool('name1'), true);
        $collection3 = $collection2->withValue(SearchAttributeKey::forBool('name2'), false);

        \Testo\Assert::null($collection1->offsetGet('name1'));
        \Testo\Assert::true($collection2->offsetGet('name1'));
        \Testo\Assert::null($collection2->offsetGet('name2'));
        \Testo\Assert::true($collection3->offsetGet('name1'));
        \Testo\Assert::false($collection3->offsetGet('name2'));
    }

    #[\Testo\Test]
    public function testGet(): void
    {
        $collection = TypedSearchAttributes::empty()
            ->withValue($v1 = SearchAttributeKey::forBool('name1'), true)
            ->withValue($v2 = SearchAttributeKey::forBool('name2'), false);
        $v3 = SearchAttributeKey::forInteger('name3');

        \Testo\Assert::true($collection->get($v1));
        \Testo\Assert::false($collection->get($v2));
        \Testo\Assert::null($collection->get($v3));
    }

    #[\Testo\Test]
    public function testHasKey(): void
    {
        $collection = TypedSearchAttributes::empty()
            ->withValue($v1 = SearchAttributeKey::forBool('name1'), true)
            ->withValue($v2 = SearchAttributeKey::forBool('name2'), false);
        $v3 = SearchAttributeKey::forInteger('name3');

        \Testo\Assert::true($collection->hasKey($v1));
        \Testo\Assert::true($collection->hasKey($v2));
        \Testo\Assert::false($collection->hasKey($v3));
    }

    #[\Testo\Test]
    public function testEmpty(): void
    {
        $collection = TypedSearchAttributes::empty();

        \Testo\Assert::count($collection, 0);
        \Testo\Assert::null($collection->offsetGet('name'));
        \Testo\Assert::same(\iterator_to_array($collection, false), []);
    }

    #[\Testo\Test]
    public function testFromJsonArray(): void
    {
        $collection = TypedSearchAttributes::fromJsonArray([
            'name1' => [
                'type' => 'bool',
                'value' => true,
            ],
            'name2' => [
                'type' => 'bool',
                'value' => false,
            ],
            'name3' => [
                'type' => 'int64',
                'value' => 42,
            ],
            'name4' => [
                'type' => 'keyword',
                'value' => 'bar',
            ],
            'name5' => [
                'type' => 'float64',
                'value' => 3.14,
            ],
            'name6' => [
                'type' => 'string',
                'value' => 'foo',
            ],
            'name7' => [
                'type' => 'datetime',
                'value' => '2021-01-01T00:00:00+00:00',
            ],
            'name8' => [
                'type' => 'keyword_list',
                'value' => ['foo', 'bar'],
            ],
        ]);

        \Testo\Assert::count($collection, 8);
        \Testo\Assert::true($collection->get(SearchAttributeKey::forBool('name1')));
        \Testo\Assert::false($collection->get(SearchAttributeKey::forBool('name2')));
        \Testo\Assert::same($collection->get(SearchAttributeKey::forInteger('name3')), 42);
        \Testo\Assert::same($collection->get(SearchAttributeKey::forKeyword('name4')), 'bar');
        \Testo\Assert::same($collection->get(SearchAttributeKey::forFloat('name5')), 3.14);
        \Testo\Assert::same($collection->get(SearchAttributeKey::forText('name6')), 'foo');
        \Testo\Assert::instanceOf($collection->get(SearchAttributeKey::forDatetime('name7')), \DateTimeImmutable::class);
        \Testo\Assert::same($collection->get(SearchAttributeKey::forDatetime('name7'))->format(DATE_RFC3339), '2021-01-01T00:00:00+00:00');
        \Testo\Assert::same($collection->get(SearchAttributeKey::forKeywordList('name8')), ['foo', 'bar']);
    }

    #[\Testo\Test]
    public function testFromJsonArrayWithPascalCaseType(): void
    {
        $collection = TypedSearchAttributes::fromJsonArray([
            'name1' => [
                'type' => 'Bool',
                'value' => true,
            ],
            'name2' => [
                'type' => 'Int',
                'value' => 42,
            ],
            'name3' => [
                'type' => 'Double',
                'value' => 3.14,
            ],
            'name4' => [
                'type' => 'Keyword',
                'value' => 'bar',
            ],
            'name5' => [
                'type' => 'Text',
                'value' => 'foo',
            ],
            'name6' => [
                'type' => 'Datetime',
                'value' => '2021-01-01T00:00:00+00:00',
            ],
            'name7' => [
                'type' => 'KeywordList',
                'value' => ['foo', 'bar'],
            ],
        ]);

        \Testo\Assert::count($collection, 7);
        \Testo\Assert::true($collection->get(SearchAttributeKey::forBool('name1')));
        \Testo\Assert::same($collection->get(SearchAttributeKey::forInteger('name2')), 42);
        \Testo\Assert::same($collection->get(SearchAttributeKey::forFloat('name3')), 3.14);
        \Testo\Assert::same($collection->get(SearchAttributeKey::forKeyword('name4')), 'bar');
        \Testo\Assert::same($collection->get(SearchAttributeKey::forText('name5')), 'foo');
        \Testo\Assert::instanceOf($collection->get(SearchAttributeKey::forDatetime('name6')), \DateTimeImmutable::class);
        \Testo\Assert::same($collection->get(SearchAttributeKey::forKeywordList('name7')), ['foo', 'bar']);
    }

    #[\Testo\Test]
    public function testFromJsonArrayWithScreamingSnakeCaseType(): void
    {
        $collection = TypedSearchAttributes::fromJsonArray([
            'name1' => [
                'type' => 'INDEXED_VALUE_TYPE_BOOL',
                'value' => true,
            ],
            'name2' => [
                'type' => 'INDEXED_VALUE_TYPE_INT',
                'value' => 42,
            ],
            'name3' => [
                'type' => 'INDEXED_VALUE_TYPE_DOUBLE',
                'value' => 3.14,
            ],
            'name4' => [
                'type' => 'INDEXED_VALUE_TYPE_KEYWORD',
                'value' => 'bar',
            ],
            'name5' => [
                'type' => 'INDEXED_VALUE_TYPE_TEXT',
                'value' => 'foo',
            ],
            'name6' => [
                'type' => 'INDEXED_VALUE_TYPE_DATETIME',
                'value' => '2021-01-01T00:00:00+00:00',
            ],
            'name7' => [
                'type' => 'INDEXED_VALUE_TYPE_KEYWORD_LIST',
                'value' => ['foo', 'bar'],
            ],
        ]);

        \Testo\Assert::count($collection, 7);
        \Testo\Assert::true($collection->get(SearchAttributeKey::forBool('name1')));
        \Testo\Assert::same($collection->get(SearchAttributeKey::forInteger('name2')), 42);
        \Testo\Assert::same($collection->get(SearchAttributeKey::forFloat('name3')), 3.14);
        \Testo\Assert::same($collection->get(SearchAttributeKey::forKeyword('name4')), 'bar');
        \Testo\Assert::same($collection->get(SearchAttributeKey::forText('name5')), 'foo');
        \Testo\Assert::instanceOf($collection->get(SearchAttributeKey::forDatetime('name6')), \DateTimeImmutable::class);
        \Testo\Assert::same($collection->get(SearchAttributeKey::forKeywordList('name7')), ['foo', 'bar']);
    }

    #[\Testo\Test]
    public function testFromUntypedCollection(): void
    {
        $collection = TypedSearchAttributes::fromCollection([
            'name1' => true,
            'name2' => false,
            'name3' => 42,
            'name4' => 'bar',
            'name5' => 3.14,
            'name7' => new \DateTimeImmutable('2021-01-01T00:00:00+00:00'),
            'name8' => ['foo', 'bar'],
        ]);

        \Testo\Assert::count($collection, 7);
        \Testo\Assert::true($collection->get(SearchAttributeKey::forBool('name1')));
        \Testo\Assert::false($collection->get(SearchAttributeKey::forBool('name2')));
        \Testo\Assert::same($collection->get(SearchAttributeKey::forInteger('name3')), 42);
        \Testo\Assert::same($collection->get(SearchAttributeKey::forText('name4')), 'bar');
        \Testo\Assert::same($collection->get(SearchAttributeKey::forFloat('name5')), 3.14);
        \Testo\Assert::instanceOf($collection->get(SearchAttributeKey::forDatetime('name7')), \DateTimeImmutable::class);
        \Testo\Assert::same($collection->get(SearchAttributeKey::forDatetime('name7'))->format(DATE_RFC3339), '2021-01-01T00:00:00+00:00');
        \Testo\Assert::same($collection->get(SearchAttributeKey::forKeywordList('name8')), ['foo', 'bar']);
    }

    #[\Testo\Test]
    public function testValueTypeFromMetadataCanonical(): void
    {
        \Testo\Assert::same(ValueType::fromMetadata('bool'), ValueType::Bool);
        \Testo\Assert::same(ValueType::fromMetadata('float64'), ValueType::Float);
        \Testo\Assert::same(ValueType::fromMetadata('int64'), ValueType::Int);
        \Testo\Assert::same(ValueType::fromMetadata('keyword'), ValueType::Keyword);
        \Testo\Assert::same(ValueType::fromMetadata('keyword_list'), ValueType::KeywordList);
        \Testo\Assert::same(ValueType::fromMetadata('string'), ValueType::Text);
        \Testo\Assert::same(ValueType::fromMetadata('datetime'), ValueType::Datetime);
    }

    #[\Testo\Test]
    public function testValueTypeFromMetadataPascalCase(): void
    {
        \Testo\Assert::same(ValueType::fromMetadata('Bool'), ValueType::Bool);
        \Testo\Assert::same(ValueType::fromMetadata('Double'), ValueType::Float);
        \Testo\Assert::same(ValueType::fromMetadata('Int'), ValueType::Int);
        \Testo\Assert::same(ValueType::fromMetadata('Keyword'), ValueType::Keyword);
        \Testo\Assert::same(ValueType::fromMetadata('KeywordList'), ValueType::KeywordList);
        \Testo\Assert::same(ValueType::fromMetadata('Text'), ValueType::Text);
        \Testo\Assert::same(ValueType::fromMetadata('Datetime'), ValueType::Datetime);
    }

    #[\Testo\Test]
    public function testValueTypeFromMetadataScreamingSnakeCase(): void
    {
        \Testo\Assert::same(ValueType::fromMetadata('INDEXED_VALUE_TYPE_BOOL'), ValueType::Bool);
        \Testo\Assert::same(ValueType::fromMetadata('INDEXED_VALUE_TYPE_DOUBLE'), ValueType::Float);
        \Testo\Assert::same(ValueType::fromMetadata('INDEXED_VALUE_TYPE_INT'), ValueType::Int);
        \Testo\Assert::same(ValueType::fromMetadata('INDEXED_VALUE_TYPE_KEYWORD'), ValueType::Keyword);
        \Testo\Assert::same(ValueType::fromMetadata('INDEXED_VALUE_TYPE_KEYWORD_LIST'), ValueType::KeywordList);
        \Testo\Assert::same(ValueType::fromMetadata('INDEXED_VALUE_TYPE_TEXT'), ValueType::Text);
        \Testo\Assert::same(ValueType::fromMetadata('INDEXED_VALUE_TYPE_DATETIME'), ValueType::Datetime);
    }

    #[\Testo\Test]
    public function testValueTypeFromMetadataUnknown(): void
    {
        \Testo\Assert::null(ValueType::fromMetadata('unknown'));
        \Testo\Assert::null(ValueType::fromMetadata(''));
        \Testo\Assert::null(ValueType::fromMetadata('INDEXED_VALUE_TYPE_UNKNOWN'));
    }

    #[\Testo\Test]
    public function testValues()
    {
        $collection = TypedSearchAttributes::empty()
            ->withValue(SearchAttributeKey::forFloat('testFloat'), 1.1)
            ->withValue(SearchAttributeKey::forInteger('testInt'), -2)
            ->withValue(SearchAttributeKey::forBool('testBool'), false)
            ->withValue(SearchAttributeKey::forText('testText'), 'foo')
            ->withValue(SearchAttributeKey::forKeyword('testKeyword'), 'bar')
            ->withValue(SearchAttributeKey::forKeywordList('testKeywordList'), ['baz'])
            ->withValue(
                SearchAttributeKey::forDatetime('testDatetime'),
                new \DateTimeImmutable('2019-01-01T00:00:00Z'),
            );

        \Testo\Assert::same($collection->offsetGet('testFloat'), 1.1);

    }
}
