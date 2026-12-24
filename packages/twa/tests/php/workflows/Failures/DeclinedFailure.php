<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Exception\Failure\ApplicationFailure;

final class DeclinedFailure extends ApplicationFailure
{
    public function __construct(string $message)
    {
        parent::__construct("declined $message", 'Declined', true);
    }
}
