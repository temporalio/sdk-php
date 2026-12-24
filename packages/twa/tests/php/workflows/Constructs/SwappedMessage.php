<?php

declare(strict_types=1);

namespace App\Constructs;

final class SwappedMessage extends \RuntimeException
{
    public function __construct(string $message, string $text)
    {
        parent::__construct($text);
    }
}
