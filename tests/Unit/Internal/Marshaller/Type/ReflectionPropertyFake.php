<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Marshaller\Type;

final class ReflectionPropertyFake extends \ReflectionProperty
{
    public string $placeholder = '';

    public function __construct(
        private readonly ?\ReflectionType $fakeType,
    ) {
        parent::__construct(self::class, 'placeholder');
    }

    public function getType(): ?\ReflectionType
    {
        return $this->fakeType;
    }

    public function getName(): string
    {
        return 'test';
    }
}
