<?php

declare(strict_types=1);

namespace App\Real;

final class Settings
{
    public function __construct(
        public ?Escalation $escalation = null,
    ) {}
}
