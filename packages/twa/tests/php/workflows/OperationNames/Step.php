<?php

declare(strict_types=1);

namespace App\OperationNames;

final readonly class Step
{
    public function __construct(
        public string $activity,
        public string $undo,
    ) {}
}
