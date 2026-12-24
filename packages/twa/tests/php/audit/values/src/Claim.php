<?php

declare(strict_types=1);

namespace Example\Values;

final class Claim
{
    public bool $isOpen;
    public ?string $owner;

    /** @var list<string> */
    public array $channels;
}
