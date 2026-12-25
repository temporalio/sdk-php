<?php

declare(strict_types=1);

namespace App\Constructs;

enum Suit: string
{
    case Hearts = 'h';
    case Spades = 's';

    public function label(int $times = 1): string
    {
        return match ($this) {
            self::Hearts => 'red',
            self::Spades => 'black',
        } . $this->value . $times . $this->name;
    }

    public function isRed(): bool
    {
        return $this === self::Hearts;
    }
}
