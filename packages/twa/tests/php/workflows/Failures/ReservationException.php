<?php

declare(strict_types=1);

namespace App\Failures;

final class ReservationException extends \DomainException
{
    public function __construct(string $message)
    {
        parent::__construct("reservation: $message");
    }
}
