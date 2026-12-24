<?php

declare(strict_types=1);

namespace App\Constructs;

class FixedMessage extends \RuntimeException
{
    public function __construct(?\Throwable $cause = null)
    {
        parent::__construct('fixed', 5, $cause);
    }
}
