<?php

declare(strict_types=1);

namespace App\Constructs;

class Reworded extends \RuntimeException
{
    public function __construct(string $message)
    {
        parent::__construct('Order: ' . $message);
    }
}
